/** 正式版裡，由範例插件把推桿換到別的輸出：主程式不認識它，只看它宣告的選項。 */
import { expect, test, type Page } from '@playwright/test'
import { enable, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const card = (page: Page, name: string) => page.locator('.card').filter({ has: page.getByRole('heading', { name, exact: true }) })
const fader = (page: Page, group: string) => card(page, group).locator('[data-channel]').filter({ hasText: '音樂' })

test('範例插件的推桿_可以拖到它的另一個輸出，也可以從選單換回來，音量不變', async () => {
  world = new World('move')
  await world.addDemo()
  const app = await world.open()
  const { page } = app
  await enable(page, 'SoundFader Demo')
  await page.keyboard.press('Escape')
  const title = fader(page, '喇叭').locator('[data-title]')
  await title.scrollIntoViewIfNeeded()
  const level = await fader(page, '喇叭').getByRole('textbox').inputValue()
  await expect(fader(page, '喇叭').getByRole('slider')).toHaveAttribute('aria-disabled', 'false')

  const from = (await title.boundingBox())!
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
  await page.mouse.down()
  await page.mouse.move(from.x + from.width / 2 + 12, from.y + from.height / 2, { steps: 3 })
  await expect(page.locator('[data-moved]')).toHaveText('音樂')
  await expect(card(page, '直播混音')).toHaveAttribute('data-accepts', 'yes')
  await expect(card(page, '輸入')).toHaveAttribute('data-accepts', 'no')
  await expect(page.locator('.card[data-accepts=yes]')).toHaveCount(1)
  const to = (await card(page, '直播混音').boundingBox())!
  await page.mouse.move(to.x + 40, to.y + 14, { steps: 6 })
  await expect(card(page, '直播混音')).toHaveAttribute('data-over', '')
  await page.mouse.up()
  await expect(fader(page, '直播混音').getByRole('textbox')).toHaveValue(level)
  await expect(fader(page, '喇叭')).toHaveCount(0)
  await expect(page.locator('[data-moved], [data-accepts]')).toHaveCount(0)

  await fader(page, '直播混音').locator('[data-title]').click()
  await page.getByRole('menuitem', { name: '輸出位置' }).click()
  await page.getByRole('menuitemradio', { name: '喇叭' }).click()
  await expect(fader(page, '喇叭').getByRole('textbox')).toHaveValue(level)
  expect(app.errors).toEqual([])
  await app.quit()
})
