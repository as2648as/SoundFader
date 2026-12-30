/** 正式版從插件資料夾載入推桿樣式，在相同的內容安全政策下使用。 */
import path from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { buildStyles } from '../../scripts/build-plugin.ts'
import { enable, openPlugin, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const NEON = 'rgb(1, 2, 3)'
const buildNeon = () => buildStyles(path.join(import.meta.dirname, '../fixtures/neon'), 'styles.js')
const frame = (page: Page) => page.locator('[data-channel] .body > *').first()

/** 頁面上的樣式表裡，有幾份提到這個 class。 */
const sheets = (page: Page, name: string) =>
  page.evaluate(
    (text) => document.adoptedStyleSheets.filter((sheet) => [...sheet.cssRules].some(({ cssText }) => cssText.includes(text))).length,
    `.${name}`,
  )

async function chooseStyle(page: Page, name: string) {
  await page.getByRole('tab', { name: '樣式', exact: true }).click()
  await page.getByRole('tabpanel').getByRole('group', { name: '樣式' }).getByRole('button', { name }).click()
}

test('內建樣式_從插件資料夾載入並沿用舊版的設定，樣式表沒有被內容安全政策擋下', async () => {
  world = new World('styles-builtin')
  const app = await world.open()
  await app.reload()
  await app.page.locator('[data-channel] .body > .row').first().waitFor()
  expect(await sheets(app.page, 'row')).toBe(1)
  await expect(app.page.locator('[data-channel] .ticks')).toHaveCount(0)
  await openPlugin(app.page, '樣式')
  const styles = app.page.getByRole('tabpanel').getByRole('group', { name: '樣式' })
  await expect(styles.getByRole('button', { name: '分開' })).toHaveAttribute('aria-pressed', 'true')
  await expect(app.page.getByRole('switch', { name: '顯示刻度' })).not.toBeChecked()
  const loaded = await app.page.evaluate(() => performance.getEntriesByType('resource').map(({ name }) => name))
  expect(loaded.some((name) => name.includes('plugin.localhost/soundfader.styles/styles/'))).toBe(true)
  expect(app.errors).toEqual([])
})

test('外部樣式_同意後使用，重新開啟後直接使用，停用後移除樣式表', async () => {
  world = new World('styles-external')
  world.addPlugin('com.example.neon', 'Neon', 'styles', await buildNeon())
  const app = await world.open()
  await app.reload()
  await enable(app.page, 'Neon')
  await chooseStyle(app.page, 'Neon')
  await app.page.keyboard.press('Escape')
  await expect(frame(app.page)).toHaveCSS('border-color', NEON)
  expect(app.errors).toEqual([])
  await world.saved('settings.json', 'com.example.neon/neon')
  await app.quit()

  const again = await world.open()
  await expect(frame(again.page)).toHaveCSS('border-color', NEON)
  expect(await sheets(again.page, 'neon')).toBe(1)
  await openPlugin(again.page, 'Neon')
  await again.page.getByLabel('啟用').click()
  await expect(again.page.getByLabel('啟用')).not.toBeChecked()
  await again.page.keyboard.press('Escape')
  await expect(again.page.locator('[data-channel] .cap').first()).toBeVisible()
  expect(await sheets(again.page, 'neon')).toBe(0)
})

test('外部樣式放到畫面後無窮迴圈_仍能結束程式，重新開啟後用預設樣式並說明', async () => {
  world = new World('styles-loop')
  // 選好的樣式存檔之後才停住
  const loop = `export default [{ api: 1, id: 'loop', name: { en: 'Loop' }, solo: 'button',
    full: { size: () => ({ min: [60, 200], natural: [90, 240] }), mount() { setTimeout(() => { for (;;); }, 1500); } } }]`
  world.addPlugin('com.example.loop', 'Loop', 'styles', loop)
  const app = await world.open()
  await app.page.locator('[data-channel]').first().waitFor()
  // 畫面會停住，所以不等這些操作完成
  void enable(app.page, 'Loop')
    .then(() => chooseStyle(app.page, 'Loop'))
    .catch(() => {})
  await world.saved('settings.json', 'com.example.loop/loop')
  await new Promise((resolve) => setTimeout(resolve, 3000))
  await app.closeWindow()

  const again = await world.open()
  await expect(again.page.getByText('先不載入外部的排法、樣式與小工具')).toBeVisible()
  // 提示倒數時其他內容會比較晚出現，見 app.ts 的 BROWSER_ARGS
  await again.page.locator('[data-channel] .cap').first().waitFor()
  await openPlugin(again.page, 'Loop')
  const pane = again.page.getByRole('tabpanel')
  await expect(pane).toContainText('無法使用「Loop」的樣式')
  await expect(pane).toContainText('畫面沒有回應')
  await expect(pane.getByRole('button', { name: '重新啟動' })).toBeVisible()
})
