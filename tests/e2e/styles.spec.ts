/** 外部的推桿樣式：載入、不能用時換掉，以及停用後不留下任何東西。 */
import type { Page } from '@playwright/test'
import path from 'node:path'
import { buildStyles } from '../../scripts/build-plugin.ts'
import { plainStyle, styleModule, useExternalStyle as use } from './fake-styles.ts'
import { expect, holdKey, recordRequests, test, type PanelPage } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

const INSIDE = 'soundfader.styles/inside'
/** 主程式自己的備用樣式。 */
const FALLBACK = 'soundfader.app/fallback'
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
  test(`${name}_改用備用的樣式並提示一次，推桿仍可操作`, async ({ page, panel }) => {
    await use(page, styleModule(style), 'plain')
    if (name === '更新時拋出錯誤') await panel.slider('f2').hover()
    const notice = page.getByRole('status').filter({ hasText: '「plain」不能正常顯示' })
    await expect(notice).toBeVisible()
    expect(await current(page)).toBe(FALLBACK)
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

test('Svelte 元件更新時拋出錯誤_全部推桿改用備用的樣式，剛才的操作有效', async ({ page, panel }) => {
  await use(page, await buildNeon(), 'neon')
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  await page.evaluate(() => window.panel.setStyleOption('breaks', true))
  await panel.channel('f2').getByRole('button', { name: '靜音' }).click()
  await expect(page.getByRole('status').filter({ hasText: '「Neon」不能正常顯示' })).toBeVisible()
  expect(await current(page)).toBe(FALLBACK)
  await expect(panel.channel('f2').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
  await expectUsable(panel, 'neon')
})

test('停用外部樣式_換成備用的樣式並移除樣式表，重新啟用後恢復', async ({ page, panel }) => {
  const sheets = () =>
    page.evaluate(() => document.adoptedStyleSheets.filter((sheet) => [...sheet.cssRules].some(({ cssText }) => cssText.includes('.neon'))).length)
  await use(page, await buildNeon(), 'neon')
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  expect(await sheets()).toBe(1)
  await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'external' }))
  await expect(panel.channel('f1').locator('.cap')).toBeVisible()
  await expect.poll(sheets).toBe(0)
  await expect(page.getByRole('status').filter({ hasText: 'Neon' })).toHaveCount(0)
  // 不替使用者換成別種內建的；到面板選一種就恢復
  expect(await current(page)).toBe(FALLBACK)
  await page.evaluate((to) => window.panel.chooseStyle(to), INSIDE)
  await expect.poll(() => current(page)).toBe(INSIDE)
  await page.evaluate(() => window.panel.chooseStyle('external/neon'))

  await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'external' }))
  await expect(panel.frame('f1')).toHaveCSS('border-color', NEON)
  expect(await sheets()).toBe(1)
})

test('在各自的插件頁選外部樣式與它的選項_預覽跟著變，選項各樣式分開記住', async ({ page, panel }) => {
  await use(page, await buildNeon(), 'neon')
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name: 'Demo' }).click()
  const styles = page.getByRole('group', { name: '推桿樣式' })
  await expect(styles.getByRole('button')).toHaveText(['Neon'])
  await expect(styles.getByRole('button', { name: 'Neon' })).toHaveAttribute('aria-pressed', 'true')
  await expect(panel.frame('f1').first()).toHaveCSS('border-color', NEON)
  // 沒有宣告預覽的狀態，只有「正常」，不必切換
  await expect(page.getByRole('group', { name: '預覽' })).toHaveCount(0)
  await page.getByLabel('Breaks').check()
  await page.getByRole('tab', { name: '基本樣式' }).click()
  await expect(styles.locator('[aria-pressed=true]')).toHaveCount(0)
  await expect(page.getByRole('button', { name: '預覽' })).toHaveCount(0)
  await styles.getByRole('button', { name: '音量表在內' }).click()
  await expect(panel.channel('f1').locator('.cap').first()).toBeVisible()
  await expect(page.getByRole('group', { name: '推桿帽' })).toBeVisible()
  const { style, styleOptions } = (await panel.core()).settings
  expect(style).toBe(INSIDE)
  expect(styleOptions).toEqual({ 'external/neon': { breaks: true } })
})

test('外部樣式宣告自己的預覽狀態_改選項時切過去，也能自己切換，不影響真的音量', async ({ page, panel }) => {
  const label = (name: string) => `{ en: '${name}' }`
  const style = plainStyle().replace(
    'solo:',
    `options: [
      { id: 'lit', name: ${label('Lit')}, type: 'switch', default: false, preview: 'loud' },
      { id: 'calm', name: ${label('Calm')}, type: 'switch', default: false },
    ],
    previews: [
      { key: 'loud', name: ${label('Loud')}, fader: { sound: 3, db: -20 }, master: { muted: true } },
      { key: 'gone', name: ${label('Gone')}, fader: { absent: true } },
    ],
    solo:`,
  )
  await use(page, styleModule(style), 'plain')
  const before = (await panel.core()).faders
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name: 'Demo' }).click()
  const states = page.getByRole('group', { name: '預覽' })
  await expect(states.getByRole('button')).toHaveText(['正常', 'Loud', 'Gone'])
  await page.getByLabel('Calm').check()
  await expect(states.getByRole('button', { name: '正常' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByLabel('Lit').check()
  await expect(states.getByRole('button', { name: 'Loud' })).toHaveAttribute('aria-pressed', 'true')
  const [fader, master] = [panel.channel('f1').first(), panel.channel('dac').first()]
  await expect(fader).toHaveAttribute('data-overload')
  await expect(master).not.toHaveAttribute('data-overload')
  await expect(fader.locator('[data-level-input]')).toHaveValue('-20.0')
  const mute = (of: typeof fader) => of.getByRole('button', { name: '靜音', includeHidden: true })
  await expect(mute(fader)).toHaveAttribute('aria-pressed', 'false')
  await expect(mute(master)).toHaveAttribute('aria-pressed', 'true')
  await states.getByRole('button', { name: 'Gone' }).press('Enter')
  await expect(fader).not.toHaveAttribute('data-overload')
  expect((await panel.core()).faders).toEqual(before)
  await page.keyboard.press('Escape')
  await expect(panel.channel('f1')).not.toHaveAttribute('data-overload')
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
