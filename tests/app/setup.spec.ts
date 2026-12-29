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

test('第一次開啟_中途關閉後從頭開始，完成後不再出現，留在系統匣時也一樣', async () => {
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
  await showOutput(again.page)
  expect(again.errors).toEqual([])
  await expect.poll(() => settings().firstRun).toBe(false)
  await again.kill()

  const last = await world.open()
  await showOutput(last.page)
  await expect(last.page.locator('[data-setup]')).toHaveCount(0)
})
