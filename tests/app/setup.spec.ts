/** 正式版第一次開啟：插件區沒有 Windows 音效，所以只能選 Matrix。 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const setup = (page: Page, name: string) => page.locator(`[data-setup=${name}]`)
/** 接上路由的輸出；其他輸出只有總推桿。 */
async function showOutput(page: Page) {
  await page.getByRole('tab', { name: 'Studio DAC ASIO' }).click()
  await expect(page.locator('[data-channel]', { hasText: '系統' })).toBeVisible()
}
const settings = () => JSON.parse(readFileSync(path.join(world.data, 'settings.json'), 'utf8')).settings

test('第一次開啟與教學_中途關閉後再出現，完成後不再出現；視窗都留在系統匣', async () => {
  world = new World('setup', true)
  const app = await world.open()
  await expect(setup(app.page, 'plugins').locator('[data-plugin="soundfader.matrix"] input')).toBeChecked()
  await setup(app.page, 'plugins').locator('.primary').click()
  await expect(setup(app.page, 'faders')).toBeVisible()
  await world.saved('settings.json', 'firstRun')
  await app.kill()

  const again = await world.open()
  await again.reload()
  await setup(again.page, 'plugins').locator('.primary').click()
  const names = setup(again.page, 'faders').getByRole('textbox')
  await names.first().fill('系統')
  await expect(setup(again.page, 'faders').locator('[data-setup-fader]').first()).toContainText('系統')
  await setup(again.page, 'faders').locator('.primary').click()
  const tour = (page: Page) => page.locator('[data-tour-step]')
  await expect(tour(again.page)).toHaveAttribute('data-tour-step', 'fader')
  // 第一個輸出沒有路由，教學先切到有推桿的
  await expect(tour(again.page).locator('kbd')).toHaveText(['M', 'S'])
  expect(again.errors).toEqual([])
  await expect.poll(() => settings().firstRun).toBe(false)
  await again.kill()

  // 教學還沒看完，只有它再出現一次
  const third = await world.open()
  await expect(tour(third.page)).toBeVisible()
  await expect(third.page.locator('[data-setup]')).toHaveCount(0)
  await third.page.keyboard.press('Escape')
  await showOutput(third.page)
  await expect.poll(() => settings().tourSeen).toBe(true)
  await third.kill()

  const last = await world.open()
  await showOutput(last.page)
  await expect(tour(last.page)).toHaveCount(0)
})
