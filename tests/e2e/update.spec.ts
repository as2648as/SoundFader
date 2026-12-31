import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

const stateOf = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).update)

async function openAbout(page: Page) {
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name: '關於' }).click()
}

test.describe('有新版的訊息', () => {
  test.beforeEach(({ page }) => page.evaluate(() => window.fakeCore.offerUpdate('1.2.0', '- 新功能\n- 修正問題')))

  test('按更新_按鈕換成下載進度，完成後說明正在重新啟動', async ({ page }) => {
    const toast = page.getByRole('status')
    await expect(toast).toContainText('有新版 1.2.0')
    // 更新內容一行一項
    const notes = toast.getByText('新功能')
    expect((await notes.boundingBox())!.height).toBeGreaterThan(35)
    await toast.getByRole('button', { name: '更新', exact: true }).click()
    await expect(toast.getByRole('progressbar')).toHaveAttribute('value', '0')
    await expect(toast.getByRole('button', { name: '略過這一版' })).toHaveCount(0)
    await page.evaluate(() => window.fakeCore.setUpdate({ percent: 45 }))
    await expect(toast).toContainText('下載中 45%')
    await page.evaluate(() => window.fakeCore.setUpdate({ state: 'installing', percent: null }))
    await expect(toast).toContainText('正在重新啟動…')
  })

  test('略過這一版_訊息消失', async ({ page }) => {
    await page.getByRole('button', { name: '略過這一版' }).click()
    await expect(page.getByRole('status')).toHaveCount(0)
    await page.getByRole('button', { name: /^訊息/ }).click()
    await expect(page.getByRole('dialog')).toContainText('目前沒有訊息')
  })
})

test.describe('關於', () => {
  test('檢查更新_說明結果，有新版時可以馬上更新', async ({ page }) => {
    await openAbout(page)
    const check = page.getByRole('button', { name: '檢查更新' })
    await check.click()
    const status = page.getByRole('tabpanel').getByRole('status')
    await expect(status).toContainText('檢查中…')
    await expect(check).toBeDisabled()
    await page.evaluate(() => window.fakeCore.setUpdate({ state: 'failed', problem: { key: 'update.unreachable' } }))
    await expect(status).toContainText('無法取得更新資訊')
    await check.click()
    await page.evaluate(() => window.fakeCore.setUpdate({ state: 'latest' }))
    await expect(status).toContainText('已經是最新版本。')
    await page.evaluate(() => window.fakeCore.setUpdate({ state: 'available', version: '1.2.0', notes: '- 新功能' }))
    await expect(page.getByRole('tabpanel')).toContainText('- 新功能')
    await page.getByRole('button', { name: '更新', exact: true }).click()
    await expect(page.getByRole('progressbar')).toBeVisible()
    expect((await stateOf(page)).state).toBe('downloading')
  })

  test('選擇更新方式_存到核心並說明差別', async ({ page }) => {
    await openAbout(page)
    const mode = page.getByLabel('更新方式')
    await expect(mode).toHaveValue('ask')
    await mode.selectOption('自動更新')
    await expect(page.getByText('超過 10 分鐘沒有操作時重新啟動')).toBeVisible()
    expect(await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings.updateMode)).toBe('auto')
    await page.evaluate(() => window.fakeCore.setUpdate({ state: 'ready', version: '1.2.0' }))
    await expect(page.getByRole('status')).toContainText('閒置時會重新啟動並安裝')
  })

  test('接收測試版_預設關閉，標示找到的是測試版，關閉後不再提供', async ({ page }) => {
    await openAbout(page)
    const receive = page.getByLabel('接收測試版')
    await expect(receive).not.toBeChecked()
    await expect(page.getByText('可能不穩定')).toBeVisible()
    await receive.check()
    await page.evaluate(() => window.fakeCore.offerUpdate('1.2.0', '- 新功能', true))
    const statuses = page.getByRole('status')
    // 關於頁與跳出的訊息
    await expect(statuses.filter({ hasText: '有新版 1.2.0 (測試版)' })).toHaveCount(2)
    await receive.uncheck()
    await expect(statuses.filter({ hasText: '1.2.0' })).toHaveCount(0)
    expect(await stateOf(page)).toMatchObject({ state: 'idle', version: null })
  })

  test('免安裝版_只能選擇要不要提示，按鈕改成開啟下載頁', async ({ page }) => {
    // 和安裝版共用設定，先前選過自動更新
    await page.evaluate(() => {
      window.panel.updateSettings({ updateMode: 'auto' })
      window.fakeCore.setUpdate({ canInstall: false, state: 'available', version: '1.2.0' })
    })
    await openAbout(page)
    const mode = page.getByLabel('更新方式')
    await expect(mode).toHaveValue('ask')
    await expect(mode.getByRole('option')).toHaveCount(2)
    await page.getByRole('button', { name: '開啟下載頁' }).click()
    expect(await page.evaluate(() => window.fakeCore.openedDownloads)).toBe(1)
  })

  test('匯出診斷資料_先說明包含什麼，取消時不說明，失敗時寫出原因', async ({ page }) => {
    await openAbout(page)
    // 最小的寬版視窗也要能操作
    await page.setViewportSize({ width: 620, height: 428 })
    const tab = page.getByRole('tabpanel')
    const button = tab.getByRole('button', { name: '匯出…' })
    await expect(tab.getByText('內容包含裝置與應用程式的名稱')).toBeVisible()
    const exportAs = async (result: boolean | string) => {
      await page.evaluate((to) => (window.fakeCore.exported = typeof to === 'string' ? new Error(to) : to), result)
      await button.click()
      await expect(button).toBeEnabled()
    }
    await exportAs('磁碟空間不足')
    await expect(tab.getByRole('alert')).toHaveText('無法匯出：磁碟空間不足')
    await exportAs(false)
    await expect(tab.getByRole('alert')).toHaveCount(0)
    await expect(tab.getByText('已經匯出。')).toHaveCount(0)
    await exportAs(true)
    await expect(tab.getByText('已經匯出。')).toBeInViewport()
  })

  test('記錄記憶體與 CPU 用量_預設關閉，打開後存到核心', async ({ page }) => {
    await openAbout(page)
    await page.setViewportSize({ width: 620, height: 428 })
    const usage = page.getByLabel('記錄記憶體與 CPU 用量')
    await expect(usage).not.toBeChecked()
    await usage.check()
    expect(await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings.logUsage)).toBe(true)
  })
})

test('編輯版面與開著對話框_回報不能重新啟動，結束後恢復', async ({ page, panel }) => {
  // 關閉時縮到系統匣，第一次才有說明的對話框
  await page.evaluate(() => window.panel.updateSettings({ closeToTray: true }))
  const activity = () => page.evaluate(() => window.fakeCore.activity)
  await expect.poll(activity).toEqual([false])
  await panel.startEditing()
  await expect.poll(activity).toEqual([false, true])
  await page.keyboard.press('Escape')
  await expect.poll(activity).toEqual([false, true, false])
  await page.locator('header').getByRole('button', { name: '關閉' }).click()
  await expect.poll(activity).toEqual([false, true, false, true])
  await page.keyboard.press('Escape')
  await expect.poll(activity).toEqual([false, true, false, true, false])
  // 軟體那邊的變化不是使用者的操作
  await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -20))
  await expect(panel.level('f1')).toHaveValue('-20.0')
  expect(await activity()).toHaveLength(5)
})

test('只捲動畫面_每半分鐘最多回報一次操作', async ({ page }) => {
  await page.clock.install()
  await page.reload()
  await page.locator('[data-channel]').first().waitFor()
  const count = () => page.evaluate(() => window.fakeCore.activity.length)
  await expect.poll(count).toBe(1)
  await page.mouse.move(300, 300)
  await page.mouse.wheel(0, 50)
  await page.mouse.wheel(0, 50)
  expect(await count()).toBe(1)
  await page.clock.runFor(31_000)
  await page.mouse.wheel(0, 50)
  await page.mouse.wheel(0, 50)
  await expect.poll(count).toBe(2)
})
