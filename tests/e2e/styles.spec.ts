/** 外部的推桿樣式：載入、不能用時換掉，以及停用後不留下任何東西。 */
import type { Page } from '@playwright/test'
import path from 'node:path'
import { buildStyles } from '../../scripts/build-plugin.ts'
import { plainStyle, styleModule, useExternalStyle as use } from './fake-styles.ts'
import { expect, holdKey, painted, recordRequests, test, type PanelPage } from './fixtures.ts'

declare global {
  interface Window {
    /** 每次留下 (true) 或清除記號時，畫面上有幾支 Neon。 */
    trialLog?: [running: boolean, shown: number][]
  }
}

test.use({ viewport: { width: 900, height: 700 } })

const INSIDE = 'soundfader.styles/inside'
const NEON = 'rgb(1, 2, 3)'

const current = (page: Page) => page.evaluate(() => window.panel.style.id)
const buildNeon = () => buildStyles(path.join(import.meta.dirname, '../fixtures/neon'), 'styles.js')

/** 推桿仍然可以操作，而且設定沒有被改掉。 */
async function expectUsable(panel: PanelPage, style: string) {
  await panel.slider('f1').press('ArrowUp')
  await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
  await panel.channel('f1').getByRole('button', { name: '靜音' }).click()
  await expect.poll(async () => (await panel.core()).faders.f1.mute).toBe(true)
  expect((await panel.core()).settings.style).toBe(`external/${style}`)
}

for (const [name, style] of [
  ['沒有放上靜音', plainStyle({ before: 'parts.mute.remove(); delete parts.mute; parts.other = root;', update: 'if (!parts.mute) parts.mute = { style: {} };' })],
  ['操作區太小', plainStyle({ after: "Object.assign(parts.fader.style, { flex: 'none', width: '12px', minWidth: '0' })" })],
  ['放上時拋出錯誤', plainStyle({ before: "throw new Error('故障')" })],
  ['更新時拋出錯誤', plainStyle({ update: "if (channel.hovered) throw new Error('故障')" })],
] as const) {
  test(`${name}_改用預設樣式並提示一次，推桿仍可操作`, async ({ page, panel }) => {
    await use(page, styleModule(style), 'plain')
    if (name === '更新時拋出錯誤') await panel.slider('f2').hover()
    const notice = page.getByRole('status').filter({ hasText: '「plain」不能正常顯示' })
    await expect(notice).toBeVisible()
    expect(await current(page)).toBe(INSIDE)
    await expect(panel.channel('f1').locator('.cap')).toBeVisible()
    await expectUsable(panel, 'plain')
  })
}

/**
 * 換樣式的同時把視窗縮窄：左側的清單要等下一次才會換成上方的選擇列，推桿暫時只有 167px 寬。
 * 在同一段程式裡執行，每次都會在這個時候量到大小。
 */
const chooseWhileShrinking = (page: Page, style: string) =>
  page.evaluate(async (to) => {
    window.panel.updateSettings({ style: to })
    document.getElementById('app')!.style.width = '400px'
    const widths: number[] = []
    for (let frame = 0; frame < 6; frame++) {
      await new Promise(requestAnimationFrame)
      widths.push(document.querySelector<HTMLElement>('[data-channel=f1] .body')!.offsetWidth)
    }
    return widths
  }, style)

test('換樣式時視窗正在縮窄_暫時放不下但排好後沒有問題，繼續使用且不提示', async ({ page, panel }) => {
  await page.evaluate(() => window.useView('single', 'horizontal'))
  const widths = await chooseWhileShrinking(page, 'soundfader.styles/knob')
  // 確認真的遇到比樣式要求 (240px) 還窄的時候
  expect(widths[0]).toBeLessThan(200)
  expect(widths.at(-1)).toBeGreaterThan(240)
  expect(await current(page)).toBe('soundfader.styles/knob')
  await expect(panel.channel('f1').locator('.dial')).toBeVisible()
  await expect(page.locator('.notice')).toHaveCount(0)
})

test('Svelte 元件更新時拋出錯誤_全部推桿改用預設樣式，剛才的操作有效', async ({ page, panel }) => {
  await use(page, await buildNeon(), 'neon')
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  await page.evaluate(() => window.panel.setStyleOption('breaks', true))
  await panel.channel('f2').getByRole('button', { name: '靜音' }).click()
  await expect(page.getByRole('status').filter({ hasText: '「Neon」不能正常顯示' })).toBeVisible()
  expect(await current(page)).toBe(INSIDE)
  await expect(panel.channel('f2').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
  await expectUsable(panel, 'neon')
})

test('外部樣式_第一次放到畫面前留下記號，出現後清除', async ({ page, panel }) => {
  const marks = () => page.evaluate(() => [...window.fakeCore.trials])
  await page.evaluate(() => {
    const { fakeCore } = window
    const request = fakeCore.request.bind(fakeCore)
    window.trialLog = []
    fakeCore.request = (method, params) => {
      if (method === 'page.trial') window.trialLog!.push([(params as { running: boolean }).running, document.querySelectorAll('.neon').length])
      return request(method, params)
    }
  })
  await use(page, await buildNeon(), 'neon')
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  await expect.poll(marks).toEqual([])
  // 載入檔案一次，放到畫面一次；清除時已經在畫面上
  const log = await page.evaluate(() => window.trialLog!)
  expect(log.map(([running]) => running)).toEqual([true, false, true, false])
  expect(log[2][1]).toBe(0)
  expect(log[3][1]).toBeGreaterThan(0)
})

for (const view of ['single', 'overview'] as const) {
  test(`${view} 記號比較慢才留好_先空著，出現後重新決定名稱欄的寬度`, async ({ page, panel }) => {
    await page.evaluate((to) => {
      const { fakeCore } = window
      const request = fakeCore.request.bind(fakeCore)
      fakeCore.request = async (method, params) => {
        if (method === 'page.trial') await new Promise((done) => setTimeout(done, 200))
        return request(method, params)
      }
      window.useView(to, 'horizontal')
    }, view)
    await use(page, await buildNeon(), 'neon')
    const column = () => page.locator('.view').evaluate((element) => element.style.getPropertyValue('--title-column'))
    await expect(panel.channel('f1').getByRole('slider')).toHaveCount(0)
    await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
    await painted(page)
    const shown = await column()
    // 還沒有內容時量到的是 1px
    expect(parseFloat(shown)).toBeGreaterThan(10)
    await page.setViewportSize({ width: 901, height: 700 })
    await painted(page)
    expect(await column()).toBe(shown)
  })
}

test('停用外部樣式_換回預設樣式並移除樣式表，重新啟用後恢復', async ({ page, panel }) => {
  const sheets = () =>
    page.evaluate(() => document.adoptedStyleSheets.filter((sheet) => [...sheet.cssRules].some(({ cssText }) => cssText.includes('.neon'))).length)
  await use(page, await buildNeon(), 'neon')
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  expect(await sheets()).toBe(1)
  await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'external' }))
  await expect(panel.channel('f1').locator('.cap')).toBeVisible()
  await expect.poll(sheets).toBe(0)
  await expect(page.getByRole('status').filter({ hasText: 'Neon' })).toHaveCount(0)

  await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'external' }))
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  expect(await sheets()).toBe(1)
})

test('在外觀頁選外部樣式與它的選項_預覽跟著變，選項各樣式分開記住', async ({ page, panel }) => {
  await use(page, await buildNeon(), 'neon')
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name: '外觀' }).click()
  const styles = page.getByRole('group', { name: '推桿樣式' })
  await expect(styles.getByRole('button', { name: 'Neon' })).toHaveAttribute('aria-pressed', 'true')
  await expect(panel.frame('f1').first()).toHaveCSS('border-color', NEON)
  await expect(page.getByRole('heading', { name: '推桿帽' })).toHaveCount(0)
  await page.getByLabel('Breaks').check()
  await styles.getByRole('button', { name: '音量表在內' }).click()
  await expect(panel.channel('f1').locator('.cap').first()).toBeVisible()
  await expect(page.getByRole('heading', { name: '推桿帽' })).toBeVisible()
  const { style, styleOptions } = (await panel.core()).settings
  expect(style).toBe(INSIDE)
  expect(styleOptions).toEqual({ 'external/neon': { breaks: true } })
})

test('編輯版面時_外部樣式的無障礙資訊也標示不能操作，離開後恢復', async ({ page, panel }) => {
  await use(page, styleModule(plainStyle()), 'plain')
  const states = async () => [
    await panel.slider('f1').getAttribute('aria-disabled'),
    await panel.channel('f1').getByRole('button', { name: '靜音' }).getAttribute('aria-disabled'),
    await panel.level('f1').evaluate((input: HTMLInputElement) => input.readOnly),
  ]
  expect(await states()).toEqual(['false', 'false', false])
  await panel.startEditing()
  await expect.poll(states).toEqual(['true', 'true', true])
  await page.getByRole('button', { name: '完成' }).click()
  await expect.poll(states).toEqual(['false', 'false', false])
})

test('外部樣式載入後調整音量與靜音_無障礙資訊跟著更新', async ({ page, panel }) => {
  await use(page, styleModule(plainStyle()), 'plain')
  const mute = panel.channel('f1').getByRole('button', { name: '靜音' })
  await expect(mute).toHaveAttribute('aria-pressed', 'false')
  await mute.click()
  await expect(mute).toHaveAttribute('aria-pressed', 'true')
  await page.evaluate(() => window.fakeCore.request('fader.set', { id: 'f1', db: -20 }))
  await expect(panel.slider('f1')).toHaveAttribute('aria-valuenow', '-20')
})

test('靜音不是按鈕元素_按住 Enter 或空白鍵只切換一次', async ({ page, panel }) => {
  const before = "const mute = document.createElement('div'); mute.style.cssText = parts.mute.style.cssText; parts.mute.replaceWith(mute); parts.mute = mute"
  await use(page, styleModule(plainStyle({ before })), 'plain')
  const mute = panel.channel('f1').getByRole('button', { name: '靜音' })
  await expect(mute).toHaveJSProperty('tagName', 'DIV')
  await mute.focus()
  const sent = await recordRequests(page)
  for (const key of ['Enter', 'Space']) {
    await holdKey(page, key)
    await page.keyboard.up(key)
  }
  const pressed = (await sent.jsonValue()).filter(({ method }) => method === 'fader.mute').map(({ params }) => (params as { mute: boolean }).mute)
  expect(pressed).toEqual([true, false])
})
