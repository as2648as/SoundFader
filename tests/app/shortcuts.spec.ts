/** 正式版的快捷鍵：從設定頁與按鈕側欄指定，在視窗內按下時真的送到 Matrix。獨立的設定資料夾不會向 Windows 登記快捷鍵。 */
import { expect, test, type Page } from '@playwright/test'
import { openPlugin, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

/** 目前靜音的推桿有幾支；軟體確認後才會改變並維持。 */
const mutedCount = (page: Page) => page.locator('[data-channel]').getByRole('button', { name: '靜音' }).evaluateAll((all) => all.filter((one) => one.getAttribute('aria-pressed') === 'true').length)

/** 點一個項目的按鍵，再按新的組合。 */
async function assign(page: Page, id: string, keys: string) {
  const card = page.locator(`[data-shortcut="${id}"]`)
  await card.locator('.keys').click()
  await page.keyboard.press(keys)
}

test('在視窗內按快捷鍵_執行功能與自訂按鈕，重新開啟後仍然有效', async () => {
  world = new World('shortcuts')
  const app = await world.open()
  const { page } = app
  await page.locator('[data-channel]').first().waitFor()

  // 做一顆「按住才靜音」的按鈕，並從側欄指定快捷鍵
  await page.locator('footer').getByRole('button', { name: '編輯版面', exact: true }).click()
  await page.locator('[data-cell]').first().click()
  const inspector = page.getByRole('complementary')
  await inspector.locator('[data-use]').first().click()
  await inspector.getByRole('button', { name: '放開就恢復原狀' }).click()
  await inspector.getByRole('button', { name: '快捷鍵 未設定' }).click()
  await page.keyboard.press('Control+g')
  await expect(inspector.getByRole('button', { name: '快捷鍵 Ctrl+G' })).toBeVisible()
  // 這個資料夾不能登記，所以打開後要說明沒有生效
  await inspector.getByRole('checkbox', { name: '在其他程式中也有效' }).click()
  await expect(inspector).toContainText('目前在其他程式中沒有生效')
  await page.getByRole('button', { name: '完成', exact: true }).click()

  await page.keyboard.down('Control')
  await page.keyboard.down('g')
  await expect.poll(() => mutedCount(page)).toBeGreaterThan(0)
  await page.keyboard.up('g')
  await page.keyboard.up('Control')
  await expect.poll(() => mutedCount(page)).toBe(0)

  await openPlugin(page, '快捷鍵')
  await assign(page, 'settings', 'Control+,')
  await assign(page, 'mute', 'm')
  await assign(page, 'layout1', 'Alt+1')
  await expect(page.locator('[data-shortcut="layout1"]')).toContainText('Alt+1')
  await page.keyboard.press('Control+,')
  await expect(page.getByRole('tabpanel')).toHaveCount(0)
  await page.keyboard.press('Alt+1')
  await expect(page.locator('footer [data-layout="soundfader.layouts/list"]')).toHaveAttribute('aria-pressed', 'true')
  await page.locator('[data-channel]').first().hover()
  await page.keyboard.press('m')
  await expect.poll(() => mutedCount(page)).toBe(1)
  await page.keyboard.press('m')
  await expect.poll(() => mutedCount(page)).toBe(0)
  await Promise.all([page.waitForEvent('load'), page.keyboard.press('Control+r')])
  await page.locator('[data-channel]').first().waitFor()
  expect(app.errors).toEqual([])
  await app.quit()

  const again = await world.open()
  await again.page.locator('[data-channel]').first().waitFor()
  await again.page.keyboard.press('Control+,')
  await expect(again.page.getByRole('tabpanel')).toBeVisible()
})
