/** 狀態列的小工具：外部的從建立到移除、右鍵選單、放不下時收進「⋯」，以及出錯與停用。 */
import type { Page } from '@playwright/test'
import { chipWidget, clockWidget } from '../fixtures/clock-widget.ts'
import { enableExternal } from './fake-layouts.ts'
import { expect, painted, statusBarProblems, test } from './fixtures.ts'
import { openPanel } from './setup.ts'

/** 開啟面板，並加入、啟用提供這些小工具的外部插件。 */
async function openWithWidgets(page: Page, ...widgets: string[]) {
  await page.addInitScript({ content: `window.externalWidgets = [${widgets.join(', ')}]` })
  await openPanel(page)
  await enableExternal(page, 'widgets')
  await expect.poll(() => page.evaluate(() => window.panel.widgetsOf('external').length)).toBe(widgets.length)
  await painted(page)
}

const widget = (page: Page, id: string) => page.locator(`footer [data-widget="external/${id}"]`)
const summary = (page: Page) => page.locator('footer [data-widget="matrix/summary"]')
/** Matrix 的摘要預設不顯示。 */
const showSummary = (page: Page) => page.evaluate(() => window.panel.setWidgetShown('matrix/summary', true))
const more = (page: Page) => page.getByRole('button', { name: '其他小工具' })
const list = (page: Page) => page.getByRole('dialog', { name: '其他小工具' })
const menu = (page: Page) => page.getByRole('menu', { name: '狀態列顯示' })
const openMenu = (page: Page) => page.locator('footer').click({ button: 'right', position: { x: 4, y: 15 } })
const notice = (page: Page, name: string) => page.getByRole('status').filter({ hasText: `「${name}」` })
const saved = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)

test.use({ viewport: { width: 900, height: 700 } })

test.describe('自己走的時鐘', () => {
  test.beforeEach(({ page }) => openWithWidgets(page, clockWidget))

  test('加入後立即顯示並自己走；在插件頁改選項立即套用並存檔', async ({ page }) => {
    const text = () => widget(page, 'clock').innerText()
    await expect(widget(page, 'clock')).toHaveText(/^\d\d:\d\d:\d\d$/)
    const first = await text()
    await expect.poll(text).not.toBe(first)
    await page.evaluate(() => window.panel.updateSettings({ language: 'zh-TW' }))
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: 'Demo' }).click()
    await page.getByLabel('顯示秒').click()
    await expect(widget(page, 'clock')).toHaveText(/^\d\d:\d\d$/)
    expect((await saved(page)).widgetOptions).toEqual({ 'external/clock': { seconds: false } })
  })

  test('在插件頁關掉_停止執行並記住；再打開才重新開始', async ({ page }) => {
    const ticks = () => page.evaluate(() => window.clockTicks ?? 0)
    await expect.poll(ticks).toBeGreaterThan(0)
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: 'Demo' }).click()
    await page.getByRole('switch', { name: '時鐘' }).click()
    await expect(widget(page, 'clock')).toHaveCount(0)
    expect((await saved(page)).widgets).toEqual({ 'external/clock': false })
    const stopped = await ticks()
    await page.waitForTimeout(400)
    expect(await ticks()).toBe(stopped)
    await page.getByRole('switch', { name: '時鐘' }).click()
    await expect.poll(ticks).toBeGreaterThan(stopped)
  })

  test('停用插件_停止執行，其他小工具不變；再啟用時照原本的選擇', async ({ page }) => {
    await showSummary(page)
    await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'external' }))
    await expect(widget(page, 'clock')).toHaveCount(0)
    await expect(summary(page)).toHaveText('48 kHz · 1.3 ms')
    const stopped = await page.evaluate(() => window.clockTicks)
    await page.waitForTimeout(400)
    expect(await page.evaluate(() => window.clockTicks)).toBe(stopped)
    await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'external' }))
    await expect(widget(page, 'clock')).toBeVisible()
  })

  test('放不下時收進「⋯」_照樣走，打開清單看得到，關閉後放得下就回到狀態列', async ({ page }) => {
    await page.setViewportSize({ width: 400, height: 428 })
    await page.evaluate(() => window.panel.editor.enter())
    await expect(widget(page, 'clock')).toBeHidden()
    const ticks = () => page.evaluate(() => window.clockTicks ?? 0)
    const before = await ticks()
    await expect.poll(ticks).toBeGreaterThan(before)
    await more(page).press('Enter')
    const clock = list(page).getByRole('group', { name: '時鐘' })
    await expect(clock).toHaveText(/^\d\d:\d\d:\d\d$/)
    const first = await clock.innerText()
    await expect.poll(() => clock.innerText()).not.toBe(first)
    await expect(list(page)).toBeInViewport({ ratio: 1 })
    await page.keyboard.press('Escape')
    await expect(more(page)).toBeFocused()
    await page.setViewportSize({ width: 900, height: 700 })
    await expect(widget(page, 'clock')).toHaveText(/^\d\d:\d\d:\d\d$/)
    await expect(more(page)).toBeHidden()
  })
})

test.describe('現成零件', () => {
  const MUTE = `{ type: 'set', until: 'press', items: [{ faders: ['f1'], mute: true }] }`

  test('有動作時是按鈕_和自訂按鈕走同一條路；編輯版面時沒有作用', async ({ panel, page }) => {
    await openWithWidgets(page, chipWidget({ id: 'mute', chip: `{ text: 'Mic', tip: 'Mute the mic', state: 'warning', action: ${MUTE} }` }))
    const button = widget(page, 'mute').getByRole('button', { name: 'Mic：Mute the mic' })
    await button.press('Enter')
    await expect.poll(async () => (await panel.core()).faders.f1.mute).toBe(true)
    await panel.startEditing()
    await button.click()
    await painted(page)
    expect((await panel.core()).faders.f1.mute).toBe(true)
  })

  test('有內容時在上方開啟_只用鍵盤也能開關，焦點回到按鈕，關閉時執行收尾', async ({ page }) => {
    const popup = `(element) => {
      element.append(Object.assign(document.createElement('button'), { textContent: 'Inside' }))
      return () => (document.body.dataset.closed = 'yes')
    }`
    await openWithWidgets(page, chipWidget({ id: 'open', chip: `{ text: 'Open', tip: 'Details', popup: ${popup} }` }))
    const button = widget(page, 'open').getByRole('button')
    const opened = page.getByRole('dialog', { name: 'Details' })
    await button.press('Enter')
    await expect(button).toHaveAttribute('aria-expanded', 'true')
    await page.keyboard.press('Tab')
    await expect(opened.getByRole('button', { name: 'Inside' })).toBeFocused()
    const [box, bar] = [(await opened.boundingBox())!, (await page.locator('footer').boundingBox())!]
    expect(box.y + box.height).toBeLessThanOrEqual(bar.y)
    await page.keyboard.press('Escape')
    await expect(opened).toHaveCount(0)
    await expect(button).toBeFocused()
    await expect(page.locator('body')).toHaveAttribute('data-closed', 'yes')
    // 再按一次同一個按鈕也會關閉
    await button.click()
    await expect(opened).toBeVisible()
    await button.click()
    await expect(opened).toHaveCount(0)
  })

  test('收進「⋯」的小工具_一樣打得開，內容開在「⋯」旁邊', async ({ page }) => {
    await openWithWidgets(page, chipWidget({ id: 'open', chip: `{ text: 'Open', popup: (element) => { element.textContent = 'Inside' } }` }))
    await page.setViewportSize({ width: 400, height: 428 })
    await page.evaluate(() => window.panel.editor.enter())
    await more(page).click()
    await list(page).getByRole('button', { name: 'Open' }).click()
    const opened = page.getByRole('dialog', { name: 'Open' })
    await expect(opened).toHaveText('Inside')
    await expect(opened).toBeInViewport({ ratio: 1 })
    await page.keyboard.press('Escape')
    await expect(more(page)).toBeFocused()
  })

  test('小工具存自己的資料_記在自己底下，不影響排法存的內容', async ({ page }) => {
    await openWithWidgets(page, chipWidget({ id: 'note', update: 'chip.update({ text: String(host.data?.count) })' }))
    await page.evaluate(() => window.widgetHost.save({ count: 7 }))
    await expect(widget(page, 'note')).toHaveText('7')
    const { layoutShared } = await page.evaluate(() => window.fakeCore.request('state.get', {}))
    expect(layoutShared).toEqual({ 'external/note': { count: 7 } })
  })

  test('忘了移除音量表_關掉小工具後主程式會清掉', async ({ page }) => {
    await openWithWidgets(page, chipWidget({ id: 'level', before: `host.meter('dac').watch(() => {})(target)` }))
    // 自己畫的排法也會留意過載，換成別種才看得出小工具用掉多少
    await page.evaluate(() => window.useView('overview'))
    const watching = () => page.evaluate(() => window.panel.meters.watching)
    const before = await watching()
    await page.evaluate(() => window.panel.setWidgetShown('external/level', false))
    await expect(widget(page, 'level')).toHaveCount(0)
    // 小工具自己的一個，加上接口留意過載的一個
    expect(await watching()).toBe(before - 2)
  })
})

test.describe('右鍵選單', () => {
  test('插件宣告預設不顯示的_列在選單但沒有勾選，打開後記住；沒有宣告的照舊顯示', async ({ page }) => {
    await openWithWidgets(page, clockWidget, chipWidget({ id: 'extra', hidden: true }))
    await expect(widget(page, 'clock')).toBeVisible()
    await expect(widget(page, 'extra')).toHaveCount(0)
    await expect(summary(page)).toHaveCount(0)
    await openMenu(page)
    const items = menu(page).getByRole('menuitemcheckbox')
    expect(await items.evaluateAll((all) => all.map((one) => one.getAttribute('aria-checked')))).toEqual(['false', 'true', 'false'])
    await items.nth(0).click()
    await items.nth(2).click()
    await expect(summary(page)).toBeVisible()
    await expect(widget(page, 'extra')).toBeVisible()
    expect((await saved(page)).widgets).toEqual({ 'matrix/summary': true, 'external/extra': true })
  })

  test('列出全部小工具與來源_勾選立即改變，選單不關閉', async ({ page }) => {
    await openWithWidgets(page, clockWidget, chipWidget({ id: 'other', name: 'Other' }))
    await showSummary(page)
    await openMenu(page)
    const items = menu(page).getByRole('menuitemcheckbox')
    await expect(items).toHaveText([/取樣率與延遲\s*Matrix/, /時鐘\s*Demo/, /Other\s*Demo/])
    await items.nth(0).click()
    await expect(items.nth(0)).toHaveAttribute('aria-checked', 'false')
    await expect(summary(page)).toHaveCount(0)
    await items.nth(1).click()
    await expect(widget(page, 'clock')).toHaveCount(0)
    await expect(widget(page, 'other')).toBeVisible()
    await items.nth(0).click()
    await expect(summary(page)).toBeVisible()
    expect((await saved(page)).widgets).toEqual({ 'matrix/summary': true, 'external/clock': false })
    await page.keyboard.press('Escape')
    await expect(menu(page)).toHaveCount(0)
  })

  test('只用鍵盤_從狀態列的按鈕開啟選單，選擇後焦點回到原處', async ({ page }) => {
    await showSummary(page)
    const settings = page.getByRole('button', { name: '設定', exact: true })
    await settings.focus()
    await page.keyboard.press('Shift+F10')
    await expect(menu(page).getByRole('menuitemcheckbox')).toBeFocused()
    await page.keyboard.press('Space')
    await expect(summary(page)).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(settings).toBeFocused()
  })

  test('在最小的視窗與很多小工具_選單完整留在視窗內，不蓋住狀態列', async ({ page }) => {
    await openWithWidgets(page, ...Array.from({ length: 20 }, (_, index) => chipWidget({ id: `w${index}`, name: `A very long widget name number ${index}` })))
    await page.setViewportSize({ width: 400, height: 428 })
    for (const x of [2, 398]) {
      await page.locator('footer').click({ button: 'right', position: { x, y: 15 } })
      await expect(menu(page)).toBeInViewport({ ratio: 1 })
      const [box, bar] = [(await menu(page).boundingBox())!, (await page.locator('footer').boundingBox())!]
      expect(box.y + box.height).toBeLessThanOrEqual(bar.y)
      await page.keyboard.press('Escape')
    }
  })
})

const CROWD = [
  clockWidget,
  chipWidget({ id: 'long', name: 'A widget whose name is far too long for a narrow window', chip: `{ text: 'A very long text that never fits '.repeat(5), icon: 'M2 8h12' }` }),
  ...Array.from({ length: 10 }, (_, index) => chipWidget({ id: `w${index}`, chip: `{ text: 'Widget ${index}', tip: 'Tip', popup() {} }` })),
]

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  test(`語言 ${language}_很多小工具與很長的文字，各種寬度、排法與編輯都不超出、不重疊`, async ({ page }) => {
    await openWithWidgets(page, ...CROWD)
    await showSummary(page)
    await page.evaluate((to) => {
      window.fakeCore.setWindows(true)
      window.fakeCore.addManyOutputs()
      window.panel.updateSettings({ language: to })
    }, language)
    for (const [width, height] of [[400, 428], [620, 428], [900, 700], [1920, 900]]) {
      await page.setViewportSize({ width, height })
      for (const direction of ['vertical', 'horizontal'] as const) {
        await page.evaluate((to) => window.useView('overview', to), direction)
        for (const editing of [false, true]) {
          await page.evaluate((to) => (to ? window.panel.editor.enter() : window.panel.editor.leave()), editing)
          expect(await statusBarProblems(page), `${width} ${direction} ${editing ? '編輯中' : ''}`).toEqual([])
          if (await page.locator('[data-more]').isHidden()) continue
          await page.locator('[data-more]').click()
          const popup = page.locator('[data-popup]')
          await expect(popup).toBeInViewport({ ratio: 1 })
          expect(await popup.evaluate((one) => one.scrollWidth <= one.clientWidth), `${width} 清單沒有橫向捲軸`).toBe(true)
          const [inBar, inList] = [await page.locator('footer [data-widget]:visible').count(), await popup.getByRole('group').count()]
          expect(inBar + inList, `${width} 每一個都找得到`).toBe(CROWD.length + 1)
          await page.keyboard.press('Escape')
        }
      }
    }
  })
}

test.describe('出錯與停用', () => {
  const BROKEN: [when: string, code: string, trigger?: () => void][] = [
    ['放上時拋出錯誤', chipWidget({ id: 'broken', before: `if (!window.repaired) throw new Error('測試')` })],
    ['更新時拋出錯誤', chipWidget({ id: 'broken', update: `if (!window.repaired) throw new Error('測試')` }), () => void window.fakeCore.request('fader.mute', { id: 'f1', mute: true })],
    ['自己回報錯誤', chipWidget({ id: 'broken', before: `if (!window.repaired) queueMicrotask(() => onerror(new Error('測試')))` })],
    ['更新音量時拋出錯誤', chipWidget({ id: 'broken', before: `if (!window.repaired) host.meter('f1').watch(() => { throw new Error('測試') })(target)` })],
  ]
  for (const [when, code, trigger] of BROKEN) {
    test(`${when}_只有它不顯示並說明，其他照常；從選單打開時重試`, async ({ panel, page }) => {
      await openWithWidgets(page, code, clockWidget)
      if (trigger) await page.evaluate(trigger)
      await expect(widget(page, 'broken')).toHaveCount(0)
      await expect(notice(page, 'broken')).toBeVisible()
      await expect(widget(page, 'clock')).toHaveText(/^\d\d:\d\d:\d\d$/)
      await panel.slider('f2').press('ArrowUp')
      await expect.poll(() => panel.coreLevel('f2')).toBe(-5)
      await page.evaluate(() => Object.assign(window, { repaired: true }))
      await openMenu(page)
      const item = menu(page).getByRole('menuitemcheckbox', { name: 'broken' })
      await expect(item).toHaveAttribute('aria-checked', 'false')
      await item.click()
      await expect(widget(page, 'broken')).toHaveText('broken')
    })
  }

  test('開啟內容時拋出錯誤_一樣只有它不顯示，內容也關閉', async ({ page }) => {
    await openWithWidgets(page, chipWidget({ id: 'broken', chip: `{ text: 'Open', popup() { throw new Error('測試') } }` }))
    await widget(page, 'broken').getByRole('button').click()
    await expect(widget(page, 'broken')).toHaveCount(0)
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await expect(notice(page, 'broken')).toBeVisible()
  })

  test('檔案的內容不正確_插件頁說明原因並可以重新啟動，其他小工具不受影響', async ({ page }) => {
    await page.addInitScript({ content: `window.externalWidgets = [{ api: 9, id: 'x' }]` })
    await openPanel(page)
    await enableExternal(page, 'widgets')
    await showSummary(page)
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: 'Demo' }).click()
    await expect(page.getByRole('tabpanel')).toContainText('無法使用「Demo」的小工具')
    await expect(page.getByRole('tabpanel').getByRole('button', { name: '重新啟動' })).toBeVisible()
    await expect(summary(page)).toBeVisible()
  })

  test('啟用前_說明小工具在畫面裡執行', async ({ page }) => {
    await page.evaluate(async () => {
      Object.assign(window.fakeCore, { chosenPlugin: 'Demo', chosenAbilities: ['widgets'] })
      await window.fakeCore.request('plugin.add', {})
    })
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: 'Demo' }).click()
    await page.getByLabel('啟用').click()
    await expect(page.getByRole('dialog')).toContainText('它也提供狀態列的小工具')
  })
})

test.describe('插件回報的摘要', () => {
  test('軟體離線_不顯示舊的值；停用插件後消失', async ({ page }) => {
    await showSummary(page)
    await expect(summary(page)).toHaveText('48 kHz · 1.3 ms')
    await page.evaluate(() => window.fakeCore.setOffline(true))
    await expect(summary(page)).toHaveText('—')
    await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'matrix' }))
    await expect(summary(page)).toHaveCount(0)
  })

  test('兩個插件都有_各自是一個小工具，依插件的順序', async ({ page }) => {
    await showSummary(page)
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.addWindowsSummary('192 kHz')
    })
    await expect(page.locator('footer [data-widget]')).toHaveText(['192 kHz', '48 kHz · 1.3 ms'])
  })
})

test('摘要有動作時_是按鈕，按下執行，說明用插件寫的', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.fakeCore.addWindowsSummary('Boost', {
      note: 'Mute everything',
      action: { type: 'set', until: 'stay', items: [{ faders: ['f1'], mute: true }] },
    })
  })
  await page.getByRole('button', { name: 'Boost：Mute everything' }).click()
  await expect.poll(async () => (await panel.core()).faders.f1.mute).toBe(true)
})

test('第一次開啟時不顯示_設定頁與編輯版面時照樣顯示', async ({ panel, page }) => {
  await showSummary(page)
  await page.getByRole('button', { name: '設定', exact: true }).click()
  await expect(summary(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await panel.startEditing()
  await expect(summary(page)).toBeVisible()
  await page.getByRole('button', { name: '完成' }).click()
  await page.evaluate(() => window.fakeCore.startSetup())
  await expect(page.locator('footer [data-widget]')).toHaveCount(0)
})
