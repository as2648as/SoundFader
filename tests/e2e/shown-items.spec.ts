/** 選單裡勾選要顯示的項目，以及需要授權的標示。 */
import type { Page } from '@playwright/test'
import { expect, outputButton, test } from './fixtures.ts'

const ATMOS = 'Dolby Atmos for Headphones'
const DTS = 'DTS Headphone:X'
const BUILT_IN = 'Dolby Atmos for built-in speakers'

const menu = (page: Page) => page.getByRole('menu')
const format = (page: Page, name: string) => page.getByRole('menuitemradio', { name })
const row = (page: Page, name: string) => page.getByRole('menuitemcheckbox', { name })
const formats = (page: Page) =>
  menu(page).locator('[role=menuitemradio][data-item*="windows/spatial-"]').evaluateAll((all) => all.map((one) => one.textContent!.trim().replace(/\s+/g, ' ')))

/** 打開一個 Windows 輸出的虛擬音效選單。 */
async function openMenu(page: Page, output = '喇叭') {
  await outputButton(page, output).click()
  await page.getByRole('button', { name: /^虛擬音效/ }).click()
  await expect(menu(page)).toBeVisible()
}

/** 選單超出畫面、內容被切掉，或文字超出自己的一列。 */
const problems = (page: Page) =>
  page.evaluate(() => {
    const popup = document.querySelector('.popup')!
    const box = popup.getBoundingClientRect()
    const found = box.left < 0 || box.top < 0 || box.right > innerWidth || box.bottom > innerHeight ? ['選單超出畫面'] : []
    for (const element of popup.querySelectorAll('.menu, button, p')) {
      if (element.scrollWidth > element.clientWidth + 1) found.push(`超出範圍：${element.textContent}`)
    }
    return found
  })

/** Windows 有 Dolby、DTS 與兩種製造商才能授權的格式。 */
const installFormats = (page: Page) =>
  page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.fakeCore.addFormats()
  })

test('用滑鼠勾選要顯示的格式_所有裝置的選單一起改變，設定頁每種格式只有一列', async ({ page }) => {
  await installFormats(page)
  await openMenu(page)
  expect(await formats(page)).toEqual(['關閉', 'Windows Sonic for Headphones', ATMOS, DTS])
  await page.getByRole('menuitem', { name: '選擇要顯示的格式…' }).click()
  await expect(row(page, BUILT_IN)).toHaveAttribute('aria-checked', 'false')
  await expect(row(page, BUILT_IN)).toContainText('僅適用於製造商已授權的電腦')
  await row(page, BUILT_IN).click()
  await row(page, ATMOS).click()
  await expect(row(page, ATMOS)).toHaveAttribute('aria-checked', 'false')
  await page.getByRole('menuitem', { name: '完成' }).click()
  expect(await formats(page)).toEqual(['關閉', 'Windows Sonic for Headphones', DTS, BUILT_IN])

  await page.keyboard.press('Escape')
  await openMenu(page, '耳機')
  expect(await formats(page)).toEqual(['關閉', 'Windows Sonic for Headphones', DTS, BUILT_IN])
  await page.keyboard.press('Escape')

  await page.getByRole('button', { name: '設定', exact: true }).click()
  await page.getByRole('tab', { name: 'Windows', exact: true }).click()
  await page.getByRole('tabpanel').locator('button[aria-expanded=false]', { hasText: '已隱藏' }).click()
  const hidden = page.getByRole('tabpanel').locator('.row', { has: page.getByRole('button', { name: /^重新顯示/ }) }).filter({ hasText: '虛擬音效' })
  await expect(hidden).toHaveText([/Dolby Atmos for Headphones/, /DTS:X Ultra/])
})

test('只用鍵盤勾選與恢復_焦點留在選單裡', async ({ page }) => {
  await installFormats(page)
  await openMenu(page)
  const choose = page.getByRole('menuitem', { name: '選擇要顯示的格式…' })
  await choose.focus()
  await page.keyboard.press('Enter')
  await expect(row(page, 'Windows Sonic')).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Space')
  await expect(row(page, ATMOS)).toHaveAttribute('aria-checked', 'false')
  await expect(row(page, ATMOS)).toBeFocused()
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  await expect(choose).toBeFocused()
  await expect(format(page, ATMOS)).toHaveCount(0)

  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  await expect(format(page, ATMOS)).toBeVisible()
})

test('使用中的格式取消勾選_目前的裝置仍顯示，其他裝置不列出', async ({ page }) => {
  await installFormats(page)
  await openMenu(page)
  await format(page, ATMOS).click()
  await expect(menu(page)).toHaveCount(0)
  await openMenu(page)
  await page.getByRole('menuitem', { name: '選擇要顯示的格式…' }).click()
  await row(page, ATMOS).click()
  await expect(row(page, ATMOS)).toHaveAttribute('aria-checked', 'false')
  await page.getByRole('menuitem', { name: '完成' }).click()
  await expect(format(page, ATMOS)).toHaveAttribute('aria-checked', 'true')
  await page.keyboard.press('Escape')
  await openMenu(page, '耳機')
  await expect(format(page, ATMOS)).toHaveCount(0)
})

test('選了沒有授權的格式_選單留著說明並可開啟 App，取得授權後再選就成功', async ({ page }) => {
  await installFormats(page)
  await page.evaluate(() => window.fakeCore.unlicensed.add('dts'))
  await openMenu(page)
  await format(page, DTS).click()
  await expect(menu(page)).toContainText('目前沒有有效的授權，可能已到期或尚未購買。取得授權後，再次選擇即可使用。')
  await expect(format(page, DTS)).toContainText('需要授權')
  await expect(format(page, '關閉')).toHaveAttribute('aria-checked', 'true')
  await page.getByRole('menuitem', { name: '開啟 DTS Sound Unbound' }).click()
  await expect(menu(page)).toHaveCount(0)
  expect(await page.evaluate(() => window.fakeCore.commands)).toEqual(['windows/open-dts'])

  // 標示跟著格式，其他裝置也看得到
  await openMenu(page, '耳機')
  await expect(format(page, DTS)).toContainText('需要授權')
  await page.evaluate(() => window.fakeCore.unlicensed.clear())
  await format(page, DTS).click()
  await expect(menu(page)).toHaveCount(0)
  await openMenu(page)
  await expect(format(page, DTS)).not.toContainText('需要授權')
})

test('製造商才能授權的格式選了失敗_說明這台電腦無法使用，沒有開啟 App 的按鈕', async ({ page }) => {
  await installFormats(page)
  await page.evaluate(() => {
    window.fakeCore.unlicensed.add('speakers')
    void window.fakeCore.request('option.item.update', { id: 'windows/spatial-ws', item: 'speakers', hidden: false })
  })
  await openMenu(page)
  await format(page, BUILT_IN).click()
  await expect(menu(page)).toContainText('此格式需要電腦製造商的授權，這台電腦無法使用。')
  await expect(page.getByRole('menuitem', { name: /^開啟/ })).toHaveCount(0)
})

test('選單下方剛好放得下時出現授權說明_往上移，不超出畫面', async ({ page }) => {
  await installFormats(page)
  await page.evaluate(() => window.fakeCore.unlicensed.add('dts'))
  await openMenu(page)
  const popup = page.locator('.popup')
  const box = (await popup.boundingBox())!
  await page.setViewportSize({ width: 1180, height: Math.ceil(box.y + box.height) + 10 })
  await format(page, DTS).click()
  await expect(menu(page).getByRole('status')).toBeVisible()
  await expect.poll(async () => (await popup.boundingBox())!.y).toBeLessThan(box.y)
  await expect.poll(() => problems(page)).toEqual([])
})

for (const [width, height] of [[620, 428], [400, 428]] as const) {
  for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
    test(`視窗 ${width}×${height} ${language}_勾選清單與授權說明都不超出畫面`, async ({ page }, info) => {
      await installFormats(page)
      await page.setViewportSize({ width, height })
      await page.evaluate((to) => {
        window.panel.updateSettings({ language: to })
        window.useView('single')
        for (const id of ['dts', 'dolby', 'speakers', 'ultra']) {
          window.fakeCore.unlicensed.add(id)
          void window.fakeCore.request('option.item.update', { id: 'windows/spatial-ws', item: id, hidden: false })
        }
        window.panel.selectGroup('ws')
      }, language)
      await page.locator('.options button').first().click()
      for (const name of [DTS, BUILT_IN]) {
        await format(page, name).click()
        await expect(menu(page).getByRole('status')).toBeInViewport({ ratio: 1 })
        await expect.poll(() => problems(page)).toEqual([])
      }
      await format(page, DTS).click()
      await expect(menu(page).getByRole('status')).toBeVisible()
      await expect.poll(() => problems(page)).toEqual([])
      await page.screenshot({ path: info.outputPath('mark.png') })
      await page.locator('[data-item^=checklist]').click()
      await expect(row(page, BUILT_IN)).toBeVisible()
      await expect.poll(() => problems(page)).toEqual([])
      await page.screenshot({ path: info.outputPath('checklist.png') })
    })
  }
}
