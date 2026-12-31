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
  await page.locator('.list [data-name][aria-label*="Studio DAC ASIO"]').click()
  await expect(page.locator('[data-channel]', { hasText: '系統' })).toBeVisible()
}
/** 總輸出沒有給使用者挑，完成後都要看得到：清單每一列能靜音與調音量，主畫面也有它。 */
async function expectMasters(page: Page) {
  const rows = page.locator('.list .row')
  await expect(rows.first()).toBeVisible()
  const count = await rows.count()
  expect(count).toBeGreaterThan(1)
  await expect(rows.locator('.volume [role=slider]')).toHaveCount(count)
  await expect(rows.locator('button.mute')).toHaveCount(count)
  await page.locator('.list [data-name][aria-label*="Studio DAC ASIO"]').click()
  await expect(page.locator('[data-channel]', { hasText: '總輸出' })).toBeVisible()
  await world.saved('layout.json', '"groupOrder"')
  const { faders } = JSON.parse(readFileSync(path.join(world.data, 'layout.json'), 'utf8')) as {
    faders: Record<string, { source: string | null; shown: boolean | null }>
  }
  const masters = Object.values(faders).filter(({ source }) => source === null)
  expect(masters.length).toBeGreaterThanOrEqual(count)
  expect(masters.filter(({ shown }) => shown === false)).toEqual([])
}
const seen = () => JSON.parse(readFileSync(path.join(world.data, 'settings.json'), 'utf8')).remembered.seen

test('第一次開啟與教學_中途關閉後再出現，完成後不再出現；視窗都留在系統匣', async () => {
  world = new World('setup', true)
  const app = await world.open()
  await expect(setup(app.page, 'plugins').locator('[data-plugin="soundfader.matrix"] input')).toBeChecked()
  await setup(app.page, 'plugins').locator('.primary').click()
  await expect(setup(app.page, 'faders')).toBeVisible()
  await world.saved('settings.json', 'remembered')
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
  await expect.poll(seen).toEqual(['setup'])
  await again.kill()

  // 教學還沒看完，只有它再出現一次
  const third = await world.open()
  await expect(tour(third.page)).toBeVisible()
  await expect(third.page.locator('[data-setup]')).toHaveCount(0)
  await third.page.keyboard.press('Escape')
  await showOutput(third.page)
  await expect.poll(seen).toEqual(['setup', 'tour'])
  await expectMasters(third.page)
  await third.kill()

  const last = await world.open()
  await showOutput(last.page)
  await expect(tour(last.page)).toHaveCount(0)
})

test('先不建立_來源推桿都隱藏，總輸出仍可調整；按關閉就結束程式', async () => {
  world = new World('setup-later', true)
  const app = await world.open()
  await setup(app.page, 'plugins').locator('.primary').click()
  await setup(app.page, 'faders').getByRole('button', { name: '先不建立' }).click()
  await expect.poll(seen).toContain('setup')
  await app.page.keyboard.press('Escape')
  await expectMasters(app.page)
  await expect(app.page.locator('[data-channel]')).toHaveCount(1)
  await app.quit()
})
