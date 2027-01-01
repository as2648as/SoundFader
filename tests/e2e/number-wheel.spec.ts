/** 指著滑桿或數字框滾動滾輪：調整時先預覽，停下後只存一次。推桿的滾輪見 wheel.spec.ts。 */
import type { Locator, Page } from '@playwright/test'
import { expect, openLayouts, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const openSettings = async (page: Page, tab: string) => {
  await page.getByRole('button', { name: '設定', exact: true }).click()
  await page.getByRole('tab', { name: tab }).click()
}

/** 指著它滾動；`notches` 往上是正的。 */
async function turn(page: Page, target: Locator, notches: number) {
  await target.hover({ force: true })
  for (let count = 0; count < Math.abs(notches); count++) await page.mouse.wheel(0, notches > 0 ? -100 : 100)
}

const updates = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => method === 'settings.update').map(({ params }) => params)

/** 讓頁面可以捲動，並看捲了多少。 */
const scrolled = (page: Page) => page.getByRole('tabpanel').evaluate((panel) => {
  let one: Element | null = panel
  while (one && one.scrollHeight <= one.clientHeight) one = one.parentElement
  return one?.scrollTop ?? 0
})

test('滾動滑桿與數字框_一格約範圍的 1/50，馬上看到結果，停下後只存一次', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 40 } } }))
  await openSettings(page, '外觀')
  const sent = await recordRequests(page)
  const [slider, box] = [page.getByRole('slider', { name: '模糊' }), page.getByRole('spinbutton', { name: '模糊' })]
  await turn(page, slider, 3)
  await expect(slider).toHaveValue('46')
  await expect(box).toHaveValue('46')
  // 還沒停下來時只是預覽
  expect(await page.evaluate(() => window.panel.settings.background.mica.blur)).toBe(46)
  await expect.poll(() => updates(sent)).toEqual([{ background: { mica: { blur: 46 } } }])
  await turn(page, box, -1)
  await expect.poll(() => updates(sent)).toEqual([{ background: { mica: { blur: 46 } } }, { background: { mica: { blur: 44 } } }])
  await page.waitForTimeout(400)
  expect(await updates(sent)).toHaveLength(2)
})

test('按住 Shift 滾動_一格一個間隔；移到別的欄位時馬上存前一個', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 40, dim: 60 } } }))
  await openSettings(page, '外觀')
  const sent = await recordRequests(page)
  // 時間停住，所以不是等到停下才存的
  await page.clock.install()
  await page.clock.pauseAt(Date.now() + 1000)
  await page.keyboard.down('Shift')
  await turn(page, page.getByRole('slider', { name: '模糊' }), 2)
  await page.keyboard.up('Shift')
  await expect(page.getByRole('spinbutton', { name: '模糊' })).toHaveValue('42')
  expect(await updates(sent)).toEqual([])
  await turn(page, page.getByRole('slider', { name: '壓暗' }), 1)
  await expect.poll(() => updates(sent)).toEqual([{ background: { mica: { blur: 42 } } }])
  await expect(page.getByRole('spinbutton', { name: '壓暗' })).toHaveValue('62')
  await page.clock.runFor(400)
  await expect.poll(() => updates(sent)).toEqual([{ background: { mica: { blur: 42 } } }, { background: { mica: { dim: 62 } } }])
})

test('到頂、到底或停用時滾動_不改變也不捲動頁面；指著其他地方時照常捲動', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 428 })
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 100 } } }))
  await openSettings(page, '外觀')
  const slider = page.getByRole('slider', { name: '模糊' })
  await slider.scrollIntoViewIfNeeded()
  const top = await scrolled(page)
  const sent = await recordRequests(page)
  await turn(page, slider, 3)
  await page.evaluate(() => window.panel.updateSettings({ background: { mica: { blur: 0 } } }))
  await turn(page, slider, -3)
  await page.waitForTimeout(400)
  expect(await updates(sent)).toEqual([{ background: { mica: { blur: 0 } } }])
  expect(await scrolled(page)).toBe(top)
  await page.evaluate(() => window.panel.updateSettings({ background: { mica: { blur: 50 } } }))
  await slider.evaluate((one) => ((one as HTMLInputElement).disabled = true))
  await turn(page, slider, -3)
  await page.waitForTimeout(400)
  expect(await updates(sent)).toHaveLength(2)
  expect(await scrolled(page)).toBe(top)
  await turn(page, page.getByRole('heading', { name: '外觀' }), -1)
  await expect.poll(() => scrolled(page)).not.toBe(top)
})

test('捲動頁面途中經過滑桿_不改變數值', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 40 } } }))
  await openSettings(page, '外觀')
  const sent = await recordRequests(page)
  // 瀏覽器開始捲動後送出的事件不能取消
  await page.getByRole('slider', { name: '模糊' }).evaluate((slider) => {
    for (let count = 0; count < 3; count++) slider.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true, cancelable: false }))
  })
  await page.waitForTimeout(400)
  expect(await updates(sent)).toEqual([])
  await expect(page.getByRole('spinbutton', { name: '模糊' })).toHaveValue('40')
})

test('觸控板的小量滾動_累積到一格才改變', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 40 } } }))
  await openSettings(page, '外觀')
  const slider = page.getByRole('slider', { name: '模糊' })
  await slider.hover()
  for (let count = 0; count < 9; count++) await page.mouse.wheel(0, -10)
  await page.waitForTimeout(50)
  await expect(slider).toHaveValue('40')
  await page.mouse.wheel(0, -10)
  await expect(slider).toHaveValue('42')
})

test('推桿高度是自動時滾動_從量到的高度開始並改成固定', async ({ panel, page }) => {
  await page.evaluate(() => window.useLayout('flow', { direction: 'vertical' }))
  const popup = await openLayouts(page)
  const slider = popup.getByRole('slider', { name: '推桿高度' })
  const automatic = Number(await slider.inputValue())
  const sent = await recordRequests(page)
  await turn(page, slider, -1)
  // 80 到 600，一格 10
  await expect(slider).toHaveValue(String(automatic - 10))
  await expect(popup.getByRole('group', { name: '推桿高度' }).getByRole('checkbox')).not.toBeChecked()
  await expect.poll(() => panel.slider('f1').evaluate((one) => (one as HTMLElement).offsetHeight)).toBe(automatic - 10)
  await expect.poll(() => updates(sent)).toEqual([{ layoutOptions: { 'soundfader.layouts/flow': { verticalHeight: automatic - 10 } } }])
})

test('格數很多的欄位_一格只改一個間隔；剛滾動完就輸入數字，只存輸入的', async ({ page }) => {
  await openSettings(page, 'Matrix')
  await page.getByRole('button', { name: '變更…' }).click()
  const port = page.getByRole('dialog').getByRole('spinbutton', { name: '連接埠' })
  await turn(page, port, 2)
  await expect(port).toHaveValue('6982')
  await port.fill('7000')
  await port.press('Tab')
  await page.waitForTimeout(400)
  await expect(port).toHaveValue('7000')
})

test('拖動滑桿_放開後只存一次', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica', mica: { blur: 0 } } }))
  await openSettings(page, '外觀')
  const sent = await recordRequests(page)
  const slider = page.getByRole('slider', { name: '模糊' })
  const box = (await slider.boundingBox())!
  await page.mouse.move(box.x + 8, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 8 })
  const shown = await page.evaluate(() => window.panel.settings.background.mica.blur)
  expect(shown).toBeGreaterThan(40)
  expect(await updates(sent)).toEqual([])
  await page.mouse.up()
  await expect.poll(() => updates(sent)).toEqual([{ background: { mica: { blur: shown } } }])
})
