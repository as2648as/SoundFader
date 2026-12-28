/** 正式版從插件資料夾載入排法。預覽頁不經過主程式，也沒有相同的內容安全政策，所以要另外測。 */
import { expect, test, type Page } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

/** 工具列的「總覽排法」裡，每一種排法的按鈕。 */
async function openLayouts(page: Page) {
  await page.getByRole('button', { name: '總覽排法' }).click()
  return page.getByRole('group', { name: '總覽排法' }).locator('.layouts button')
}

test('內建排法_從插件資料夾載入並沿用舊版的每列幾組，沒有被內容安全政策擋下', async () => {
  world = new World('builtin')
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  const layouts = await openLayouts(app.page)
  await expect(layouts).toHaveText(['靠左貼齊', '填滿空間', '收合側欄'])
  await expect(layouts.first()).toHaveAttribute('aria-pressed', 'true')
  await expect(app.page.getByRole('group', { name: '每列幾組' }).getByRole('button', { name: '2' })).toHaveAttribute('aria-pressed', 'true')
  expect(app.errors).toEqual([])
})
