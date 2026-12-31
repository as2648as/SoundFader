/** 正式版從插件資料夾載入狀態列的小工具，並沿用舊版存檔的摘要位置。 */
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { clockWidget } from '../fixtures/clock-widget.ts'
import { enable, expectWithheld, openPlugin, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const widget = (page: Page, id: string) => page.locator(`footer [data-widget="${id}"]`)
const CLOCK = 'com.example.clock/clock'
const SUMMARY = 'soundfader.matrix/summary'

test('時鐘_同意後立即顯示並自己走，沒有被內容安全政策擋下；關掉後重新開啟仍不顯示。Matrix 的摘要打開後才顯示', async () => {
  world = new World('widget-clock')
  world.addPlugin('com.example.clock', 'Clock kit', 'widgets', `export default [${clockWidget}]`)
  const app = await world.open()
  await app.reload()
  await enable(app.page, 'Clock kit')
  const clock = widget(app.page, CLOCK)
  await expect(clock).toHaveText(/^\d\d:\d\d:\d\d$/)
  const first = await clock.innerText()
  await expect.poll(() => clock.innerText()).not.toBe(first)
  await expect(widget(app.page, SUMMARY)).toHaveCount(0)
  await app.page.getByRole('tab', { name: 'Matrix', exact: true }).click()
  await app.page.getByRole('switch', { name: '取樣率與延遲' }).click()
  await expect(widget(app.page, SUMMARY)).toContainText('kHz')
  await app.page.getByRole('tab', { name: 'Clock kit', exact: true }).click()
  await app.page.getByRole('switch', { name: '時鐘' }).click()
  await expect(clock).toHaveCount(0)
  expect(app.errors).toEqual([])
  await world.saved('settings.json', CLOCK)
  await app.quit()

  const again = await world.open()
  await expect(widget(again.page, SUMMARY)).toContainText('kHz')
  await expect(widget(again.page, CLOCK)).toHaveCount(0)
  await openPlugin(again.page, 'Clock kit')
  await again.page.getByRole('switch', { name: '時鐘' }).click()
  await expect(widget(again.page, CLOCK)).toHaveText(/^\d\d:\d\d:\d\d$/)
})

test('小工具讓畫面停住_仍能結束程式，重新開啟後先不載入並說明', async () => {
  world = new World('widget-loop')
  const loop = `export default [{ api: 1, id: 'loop', name: { en: 'Loop' },
    mount() { setTimeout(() => { for (;;); }, 1500); return { update() {}, unmount() {} } } }]`
  world.addPlugin('com.example.loop', 'Loop kit', 'widgets', loop)
  const app = await world.open()
  await app.page.locator('[data-channel]').first().waitFor()
  // 畫面會停住，所以不等這些操作完成
  void enable(app.page, 'Loop kit').catch(() => {})
  await world.saved('settings.json', 'com.example.loop')
  await new Promise((resolve) => setTimeout(resolve, 3000))
  await app.closeWindow()

  const again = await world.open()
  await expectWithheld(again.page, 'Loop kit')
  await openPlugin(again.page, 'Loop kit')
  const pane = again.page.getByRole('tabpanel')
  await expect(pane).toContainText('無法使用「Loop kit」的小工具')
  await expect(pane).toContainText('畫面沒有回應')
})

for (const [place, shown] of [['off', false], ['group', true]] as const) {
  test(`舊存檔的摘要是 ${place}_${shown ? '顯示在狀態列' : '仍不顯示'}，其他小工具不受影響`, async () => {
    world = new World(`widget-old-${place}`)
    const file = path.join(world.data, 'settings.json')
    const old = JSON.parse(readFileSync(file, 'utf8'))
    old.settings.summaries = { 'soundfader.matrix': place }
    writeFileSync(file, JSON.stringify(old))
    const app = await world.open()
    await expect(app.page.locator('.lamp.ok')).toBeVisible()
    await expect(widget(app.page, SUMMARY)).toHaveCount(shown ? 1 : 0)
    await openPlugin(app.page, 'Matrix')
    await expect(app.page.getByRole('switch', { name: '取樣率與延遲' })).toBeChecked({ checked: shown })
  })
}
