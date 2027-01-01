/** 正式版的小面板：主畫面畫好後才載入，和主視窗各自連到核心。打開會搶走使用者的焦點，所以只操作藏著的畫面。 */
import { expect, test, type Page } from '@playwright/test'
import { plainView } from '../fixtures/plain-view.ts'
import { enable, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const outputs = (page: Page) => page.locator('section[data-group]')
const slider = (page: Page) => outputs(page).first().getByRole('slider').first()

test('小面板_列出主要輸出並可以調整，主視窗的同一支跟著改變', async () => {
  world = new World('flyout')
  const app = await world.open()
  const flyout = await app.openFlyout()
  const errors: string[] = []
  flyout.on('pageerror', (error) => errors.push(error.message))
  flyout.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
  await expect(slider(flyout)).toHaveAttribute('aria-disabled', 'false')
  const id = (await outputs(flyout).first().locator('[data-channel]').first().getAttribute('data-channel'))!
  const main = app.page.locator(`[data-channel="${id}"]`).getByRole('slider')
  const before = Number(await main.getAttribute('aria-valuenow'))
  await slider(flyout).press('ArrowDown')
  await expect(main).toHaveAttribute('aria-valuenow', String(before - 1))

  expect(errors).toEqual([])
  expect(app.errors).toEqual([])
})

test('小面板使用外部排法_畫面當掉後兩個一起恢復，只算一次失敗', async () => {
  world = new World('flyout-crash')
  world.addPlugin('com.example.view', 'View', 'layouts', `export default [${plainView()}]`)
  const app = await world.open()
  await app.openFlyout()
  await enable(app.page, 'View')
  await app.page.getByRole('tab', { name: '系統匣小面板', exact: true }).click()
  await app.page.getByRole('group', { name: '排法' }).getByRole('button', { name: 'Plain', exact: true }).click()
  await app.page.keyboard.press('Escape')
  await expect((await app.openFlyout()).locator('[data-stage]')).toHaveAttribute('data-stage', 'com.example.view/plain')
  await world.saved('settings.json', 'com.example.view/plain')
  await app.crash()
  await expect((await app.openFlyout()).locator('[data-stage]')).toHaveAttribute('data-stage', 'com.example.view/plain')
  await expect(app.page.locator('.card').first()).toBeVisible()
  await expect(app.page.getByText('先不載入外部的排法、樣式與小工具')).toHaveCount(0)
})
