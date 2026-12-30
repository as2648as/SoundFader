/** 右鍵選單裡的多選一選項：平常一列，選了換成它的清單。選項由插件宣告，所以用自己取名的選項測。 */
import type { Page } from '@playwright/test'
import { expect, recordRequests, test } from './fixtures.ts'

const menu = (page: Page) => page.getByRole('menu')
const row = (page: Page, name = 'Colour') => menu(page).getByRole('menuitem', { name })
const choice = (page: Page, name: string) => menu(page).getByRole('menuitemradio', { name })
const back = (page: Page) => menu(page).getByRole('menuitem', { name: '返回' })

/** 在第一支推桿宣告一個選項。 */
const declare = (page: Page, change: object = {}) =>
  page.evaluate((more) => {
    window.fakeCore.addOption({
      id: 'matrix/colour',
      plugin: 'matrix',
      name: 'Colour',
      value: 'green',
      targets: ['f1'],
      items: ['red', 'green', 'blue'].map((id) => ({ id, name: id.toUpperCase() })),
      ...more,
    })
  }, change)

const openMenu = async (page: Page) => {
  await page.locator('[data-channel=f1] .title').click()
  await expect(menu(page)).toBeVisible()
}

test('插件宣告的選項_平常一列並顯示目前的值，選了才列出全部，選擇後送出並關閉', async ({ page }) => {
  await declare(page)
  const sent = await recordRequests(page)
  await openMenu(page)
  await expect(row(page)).toContainText('GREEN')
  await expect(menu(page).getByRole('menuitemradio')).toHaveCount(0)
  await row(page).click()
  await expect(menu(page).getByRole('menuitemradio')).toHaveText(['RED', 'GREEN', 'BLUE'])
  await expect(choice(page, 'GREEN')).toHaveAttribute('aria-checked', 'true')
  await expect(menu(page).getByRole('menuitem')).toHaveText(['返回'])
  await choice(page, 'BLUE').click()
  await expect(menu(page)).toHaveCount(0)
  expect(await sent.jsonValue()).toContainEqual({
    method: 'function.run',
    params: { function: { type: 'set', until: 'stay', items: [{ option: 'matrix/colour', item: 'blue' }] } },
  })
  await openMenu(page)
  await expect(row(page)).toContainText('BLUE')
})

test('只用鍵盤_進入時停在目前的項目，返回時停在原本那一列，可以選擇，Esc 關閉', async ({ page }) => {
  await declare(page)
  await page.locator('[data-channel=f1] .title').focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await expect(row(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(choice(page, 'GREEN')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(back(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(row(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Enter')
  await expect(menu(page)).toHaveCount(0)
  await expect(page.locator('[data-channel=f1] .title')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(row(page)).toContainText('RED')
  await row(page).press('Enter')
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
})

for (const [when, prepare, text, enabled] of [
  ['插件離線', () => window.fakeCore.setPluginState('matrix', 'offline'), 'Matrix 離線', false],
  ['選項還不能用', () => window.fakeCore.change('options', (window.fakeCore.unready.add('matrix/colour'), 'matrix/colour'), {}), '目前不能切換', false],
  ['編輯版面', () => window.panel.editor.enter(), '目前不能切換', false],
  ['還在等插件確認', () => window.fakeCore.change('options', 'matrix/colour', { pending: true }), '切換中…', true],
  ['還沒讀到目前的值', () => window.fakeCore.change('options', 'matrix/colour', { value: null }), '—', true],
  ['目前的項目已移除', () => {
    const { items } = window.panel.snapshot.options['matrix/colour']
    window.fakeCore.change('options', 'matrix/colour', { value: 'gone', items: [...items, { ...items[0], id: 'gone', name: 'Removed' }] })
  }, 'Removed', true],
] as const) {
  test(`${when}_在選項那一列看得出來`, async ({ panel, page }) => {
    await declare(page)
    await page.evaluate(prepare)
    // 編輯版面時點名稱是開啟側欄
    await panel.channel('f1').click({ button: 'right', position: { x: 5, y: 30 } })
    await expect(row(page)).toContainText(text)
    await expect(row(page)).toBeEnabled({ enabled })
  })
}

test('要再按一次確認的選項_第一次只提示，返回後那一列仍看得出來，再選一次才改變', async ({ page }) => {
  await declare(page, { risky: true })
  const value = () => page.evaluate(() => window.panel.snapshot.options['matrix/colour'].value)
  await openMenu(page)
  await row(page).click()
  await choice(page, 'BLUE').click()
  await expect(choice(page, '再按一次確認')).toBeVisible()
  await back(page).click()
  await expect(row(page)).toContainText('再按一次確認')
  await row(page).click()
  expect(await value()).toBe('green')
  await choice(page, '再按一次確認').click()
  await expect(menu(page)).toHaveCount(0)
  expect(await value()).toBe('blue')
})

test('清單開著時插件拿掉選項_回到選單，其他項目照常', async ({ page }) => {
  await declare(page)
  await openMenu(page)
  await row(page).click()
  await page.evaluate(() => window.fakeCore.change('options', 'matrix/colour', { targets: [] }))
  await expect(menu(page).getByRole('menuitemradio')).toHaveCount(0)
  await menu(page).getByRole('menuitemcheckbox', { name: '靜音' }).click()
  await expect(page.locator('[data-channel=f1]').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
})

test('從標題的標籤開啟_只有那個選項的清單，沒有返回；右鍵開啟的是完整的選單', async ({ page }) => {
  await declare(page, { targets: ['dac'], inTitle: true })
  const label = page.getByRole('button', { name: 'Colour：GREEN' })
  await label.click()
  await expect(menu(page).getByRole('menuitemradio')).toHaveText(['RED', 'GREEN', 'BLUE'])
  await expect(menu(page).getByRole('menuitem')).toHaveCount(0)
  await expect(choice(page, 'GREEN')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(label).toBeFocused()
  await page.locator('.list [data-output=dac]').click({ button: 'right' })
  await expect(row(page)).toContainText('GREEN')
  await expect(row(page, '編輯…')).toBeVisible()
})

test('從右鍵選單進入虛擬音效_授權說明與勾選清單照常，完成後回到清單，再返回選單', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.fakeCore.addFormats()
    window.fakeCore.unlicensed.add('dts')
  })
  await page.locator('.list').getByRole('button', { name: '喇叭', exact: true }).click({ button: 'right' })
  await expect(row(page, '虛擬音效')).toContainText('關閉')
  await row(page, '虛擬音效').click()
  await choice(page, 'DTS Headphone:X').click()
  await expect(menu(page).getByRole('status')).toContainText('目前沒有有效的授權')
  await row(page, '選擇要顯示的格式…').click()
  await menu(page).getByRole('menuitemcheckbox', { name: 'DTS Headphone:X' }).click()
  await row(page, '完成').click()
  await expect(row(page, '選擇要顯示的格式…')).toBeFocused()
  await expect(choice(page, 'DTS Headphone:X')).toHaveCount(0)
  await back(page).click()
  await expect(row(page, '虛擬音效')).toBeFocused()
})

for (const [width, height] of [[900, 700], [620, 428], [400, 428]] as const) {
  for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
    test(`視窗 ${width}×${height} ${language}_名稱很長時那一列與清單都不超出，值看得到開頭`, async ({ page }, info) => {
      await page.setViewportSize({ width, height })
      await page.evaluate((to) => {
        window.fakeCore.addManyOutputs()
        window.panel.updateSettings({ language: to })
        window.panel.selectGroup('ws')
        const { id } = Object.values(window.panel.snapshot.options).find(({ targets }) => targets[0] === 'w1')!
        window.fakeCore.change('options', id, { pending: true, value: 'ws2' })
      }, language)
      const problems = () =>
        page.evaluate(() => {
          const popup = document.querySelector('.popup')!.getBoundingClientRect()
          const found = popup.left < 0 || popup.top < 0 || popup.right > innerWidth || popup.bottom > innerHeight ? ['選單超出畫面'] : []
          for (const button of document.querySelectorAll('.popup .menu, .popup button')) {
            if (button.scrollWidth > button.clientWidth + 1) found.push(`超出：${button.textContent}`)
            const [name, value] = ['span:not(.symbol)', 'em'].map((part) => button.querySelector(part)?.getBoundingClientRect())
            if (value && (value.width < 40 || name!.width < 40 || name!.right > value.left)) found.push(`擠在一起：${button.textContent}`)
          }
          return found
        })
      await page.locator('[data-channel=w1] .title').click()
      await expect.poll(problems).toEqual([])
      await page.screenshot({ path: info.outputPath('row.png') })
      await menu(page).locator('[aria-haspopup=menu]').click()
      await expect(menu(page).getByRole('menuitemradio', { checked: true })).toBeInViewport({ ratio: 1 })
      await expect.poll(problems).toEqual([])
      await page.screenshot({ path: info.outputPath('list.png') })
    })
  }
}
