/** 標題列的圖釘：視窗保持在最上層。 */
import { expect, test } from './fixtures.ts'

test('按圖釘_視窗保持在最上層並存檔，再按一次還原', async ({ panel, page }) => {
  const pin = page.locator('header').getByRole('button', { name: '視窗保持在最上層' })
  const saved = async () => (await panel.core()).settings.alwaysOnTop
  await expect(pin).toHaveAttribute('aria-pressed', 'false')
  expect(await saved()).toBe(false)
  await pin.click()
  await expect(pin).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(saved).toBe(true)
  // 鍵盤也可以操作
  await pin.press('Enter')
  await expect(pin).toHaveAttribute('aria-pressed', 'false')
  await expect.poll(saved).toBe(false)
})

test('在設定改變時_圖釘跟著改變', async ({ page }) => {
  const pin = page.locator('header').getByRole('button', { name: '視窗保持在最上層' })
  await page.getByRole('button', { name: '設定', exact: true }).click()
  const field = page.getByRole('tabpanel').getByLabel('視窗保持在最上層')
  await field.click()
  await expect(pin).toHaveAttribute('aria-pressed', 'true')
  await pin.click()
  await expect(field).not.toBeChecked()
})
