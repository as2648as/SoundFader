/** 正式版：最大音量與可以調整的大小真的存檔，音量真的送到 Matrix，單純開啟時不送出。 */
import { expect, test, type Page } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

/** 第一支來源的推桿；總輸出沒有獨奏。 */
const first = (page: Page) => page.locator('[data-channel]').filter({ has: page.getByRole('button', { name: /獨奏$/ }) }).first()
const level = (page: Page) => first(page).locator('[data-level-input]')
const pads = (page: Page) => page.getByRole('separator', { name: '拖曳調整按鈕高度，雙擊還原' })
const sidebar = (page: Page) => page.getByRole('separator', { name: '拖曳調整側欄寬度，雙擊還原' })
const edit = (page: Page) => page.locator('footer').getByRole('button', { name: '編輯版面', exact: true }).click()
const done = (page: Page) => page.getByRole('button', { name: '完成', exact: true }).click()

async function setLevel(page: Page, value: string) {
  await level(page).fill(value)
  await level(page).press('Enter')
}

test('最大音量與大小_重新開啟後保留，超過時停在上限', async () => {
  world = new World('sizes-and-limit')
  const app = await world.open()
  const { page } = app
  await first(page).waitFor()
  await setLevel(page, '40')
  await expect(level(page)).toHaveValue('+12.0')

  await edit(page)
  await first(page).locator('[data-title]').click()
  await page.getByRole('complementary').getByRole('spinbutton', { name: '最大音量' }).fill('20')
  await page.keyboard.press('Enter')
  await sidebar(page).press('ArrowLeft')
  await sidebar(page).press('ArrowLeft')
  await expect.poll(() => page.getByRole('complementary').evaluate((side) => (side as HTMLElement).offsetWidth)).toBe(270)
  await pads(page).press('ArrowUp')
  await done(page)
  // 只改上限時音量不變
  await expect(level(page)).toHaveValue('+12.0')
  await setLevel(page, '40')
  await expect(level(page)).toHaveValue('+20.0')
  await world.saved('layout.json', '"maxDb": 20')
  await world.saved('settings.json', '"sidebar": 270')
  expect(app.errors).toEqual([])
  await app.quit()

  const again = await world.open()
  await expect(level(again.page)).toHaveValue('+20.0')
  await expect(first(again.page).getByRole('slider')).toHaveAttribute('aria-valuemax', '20')
  await edit(again.page)
  await first(again.page).locator('[data-title]').click()
  await expect.poll(() => again.page.getByRole('complementary').evaluate((side) => (side as HTMLElement).offsetWidth)).toBe(270)
})
