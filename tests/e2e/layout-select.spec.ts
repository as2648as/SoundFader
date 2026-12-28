/** 排法挑選與排列推桿：畫面、標題的提示、選單，以及操作推桿時延後重新排列。 */
import type { Page } from '@playwright/test'
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { openWithFakes } from './fake-layouts.ts'
import { arranged, card, expect, findProblems, overview, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 1500 } })

const title = (page: Page, id: string) => card(page, id).getByRole('heading')
const arrow = (page: Page, id: string) => card(page, id).locator('[aria-expanded]')
const shown = (page: Page, id: string) =>
  card(page, id).locator('[data-channel]').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.channel))
const run = (page: Page, method: 'fader.mute' | 'fader.solo', id: string, on: boolean) =>
  page.evaluate(([name, fader, to]) => window.fakeCore.request(name, { id: fader, mute: to, solo: to }), [method, id, on] as const)

/** 開啟總覽，用測試決定的方式挑選推桿。 */
async function open(page: Page, direction: 'vertical' | 'horizontal', select: NonNullable<LayoutPlugin['select']>) {
  await page.addInitScript({ content: `window.layoutHooks = { select: ${select} }` })
  await openWithFakes(page)
  await overview(page, direction)
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/test-hooks' }))
  await arranged(page)
}

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`${direction} 挑選推桿_依排法的順序與數量顯示，折疊後多留的推桿看得到名稱`, async ({ panel, page }) => {
    await open(page, direction, ({ groups }) =>
      Object.fromEntries(groups.filter(({ id }) => id === 'dac').map(({ id, folded }) => [id, folded ? ['dac', 'f2'] : ['dac', 'f3', 'f1']])),
    )
    const size = () => card(page, 'dac').evaluate((one) => [one.clientWidth, one.clientHeight])
    expect(await shown(page, 'dac')).toEqual(['dac', 'f3', 'f1'])
    expect(await shown(page, 'win')).toHaveLength(5)
    await expect(arrow(page, 'dac')).toHaveText('2')
    await expect(arrow(page, 'dac')).toHaveAccessibleName(/：折疊群組 \(2 支沒有顯示\)$/)
    await expect(arrow(page, 'win')).toHaveText('')
    expect(await findProblems(page)).toEqual([])
    const before = await size()

    await title(page, 'dac').click()
    await expect.poll(() => shown(page, 'dac')).toEqual(['dac', 'f2'])
    await expect(arrow(page, 'dac')).toHaveText('3')
    await expect(panel.channel('f2').locator('[data-title-text]')).toBeVisible()
    expect(await findProblems(page)).toEqual([])
    const after = await size()
    expect(direction === 'vertical' ? after[0] : after[1]).toBeLessThan(direction === 'vertical' ? before[0] : before[1])
  })
}

test('挑選的不正確_那個群組顯示全部，其他群組照用，只提示一次', async ({ page }) => {
  await page.clock.install()
  await open(page, 'horizontal', () => ({ dac: [], win: ['win'] }))
  const notice = page.getByRole('status').filter({ hasText: '「Hooks」排不出目前的畫面' })
  await expect(notice).toBeVisible()
  expect(await shown(page, 'dac')).toHaveLength(5)
  expect(await shown(page, 'win')).toEqual(['win'])
  await page.clock.runFor(7000)
  await page.setViewportSize({ width: 1000, height: 1500 })
  await arranged(page)
  await expect(notice).toHaveCount(0)
})

test('被藏起來的推桿獨奏或過載_標題亮出提示，恢復後消失', async ({ page }) => {
  await open(page, 'vertical', () => ({ dac: ['dac', 'f1'] }))
  await page.evaluate(() => window.fakeCore.holdLevels({}))
  const mark = card(page, 'dac').locator('.group-title').getByText('S', { exact: true })
  await run(page, 'fader.solo', 'f1', true)
  await expect(mark).toHaveCount(0)
  await run(page, 'fader.solo', 'f2', true)
  await expect(mark).toBeVisible()

  const color = () => arrow(page, 'dac').evaluate((element) => getComputedStyle(element).color)
  const usual = await color()
  // 看得到的推桿過載時，由它自己標示
  await page.evaluate(() => window.fakeCore.holdLevels({ f1: [3, 3] }))
  await page.waitForTimeout(200)
  expect(await color()).toBe(usual)
  await page.evaluate(() => window.fakeCore.holdLevels({ f2: [3, 3] }))
  await expect.poll(color).not.toBe(usual)
  await page.evaluate(() => (window.layoutHooks = {}))
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/fill' }))
  await expect.poll(color).toBe(usual)
})

test('群組的選單_列出被藏起來的推桿，選了就跳到看得到它的畫面', async ({ panel, page }) => {
  await open(page, 'vertical', () => ({ dac: ['dac', 'f1'] }))
  await run(page, 'fader.solo', 'f3', true)
  const name = await page.evaluate(() => window.panel.groups[0].channels.map((one) => one.title))
  await title(page, 'win').click({ button: 'right' })
  await expect(page.getByRole('menu')).not.toContainText('沒有顯示的推桿')
  await page.keyboard.press('Escape')
  await title(page, 'dac').click({ button: 'right' })
  const menu = page.getByRole('menu')
  await expect(menu).toContainText('沒有顯示的推桿')
  await expect(menu.getByRole('menuitem', { name: name[1] })).toBeVisible()
  await expect(menu.getByRole('menuitem', { name: `${name[2]} 獨奏` })).toBeVisible()
  await expect(menu.getByRole('menuitem', { name: name[0] })).toHaveCount(0)
  await menu.getByRole('menuitem', { name: name[2] }).click()
  await expect(page.locator('.view')).toHaveAttribute('data-mode', 'single')
  await expect(panel.channel('f3')).toBeInViewport({ ratio: 1 })
  await expect(menu).toHaveCount(0)
})

test('被藏起來的推桿由 AI 改過_標示在總推桿上', async ({ panel, page }) => {
  await open(page, 'vertical', () => ({ vmic: ['vmic'] }))
  await page.evaluate(() => window.fakeCore.propose())
  await page.getByRole('button', { name: '同意' }).click()
  await expect(panel.channel('vmic').locator('.ai, [data-ai]').or(panel.channel('vmic').getByText('AI', { exact: true })).first()).toBeVisible()
})

test.describe('操作推桿時狀態改變', () => {
  /** 只顯示沒有靜音的推桿。 */
  test.beforeEach(({ page }) =>
    open(page, 'vertical', ({ groups }) =>
      Object.fromEntries(groups.map(({ id, faders }) => [id, faders.filter(({ master, muted }) => master || !muted).map((fader) => fader.id)])),
    ),
  )
  const away = (page: Page) => page.mouse.move(5, 5)

  test('沒有在操作_馬上重新排列', async ({ page }) => {
    await run(page, 'fader.mute', 'f1', true)
    await expect.poll(() => shown(page, 'dac')).toEqual(['f2', 'f3', 'f4', 'dac'])
  })

  test('滑鼠停在推桿上_按靜音後仍留在原位，移開才消失', async ({ panel, page }) => {
    const before = await shown(page, 'dac')
    await panel.channel('f1').getByRole('button', { name: '靜音' }).click()
    await expect(panel.channel('f1').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
    await page.waitForTimeout(700)
    expect(await shown(page, 'dac')).toEqual(before)
    await away(page)
    await expect.poll(() => shown(page, 'dac')).toEqual(before.filter((id) => id !== 'f1'))
  })

  test('拖曳推桿時滑鼠離開它_放開後才重新排列，音量不受影響', async ({ panel, page }) => {
    const before = await shown(page, 'dac')
    const move = await panel.grab('f1')
    await move(0, -10)
    await run(page, 'fader.mute', 'f2', true)
    await move(500, -30)
    await page.waitForTimeout(700)
    expect(await shown(page, 'dac')).toEqual(before)
    const level = await panel.level('f1').inputValue()
    await page.mouse.up()
    await away(page)
    await expect.poll(() => shown(page, 'dac')).toEqual(before.filter((id) => id !== 'f2'))
    await expect(panel.level('f1')).toHaveValue(level)
  })

  test('用觸控拖曳推桿_放開後才重新排列', async ({ panel, page }) => {
    const before = await shown(page, 'dac')
    const box = (await panel.slider('f1').boundingBox())!
    const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 }
    const touch = await page.context().newCDPSession(page)
    const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', y?: number) =>
      touch.send('Input.dispatchTouchEvent', { type, touchPoints: y === undefined ? [] : [{ x: at.x, y }] })
    await send('touchStart', at.y)
    await send('touchMove', at.y - 20)
    const level = await panel.level('f1').inputValue()
    expect(level).not.toBe('-12.0')
    await run(page, 'fader.mute', 'f2', true)
    await page.waitForTimeout(700)
    expect(await shown(page, 'dac')).toEqual(before)
    await send('touchEnd')
    await expect.poll(() => shown(page, 'dac')).toEqual(before.filter((id) => id !== 'f2'))
    await expect(panel.level('f1')).toHaveValue(level)
  })

  test('輸入數值時_輸入完才重新排列', async ({ panel, page }) => {
    await panel.level('f1').click()
    await away(page)
    await panel.level('f1').fill('-3')
    await run(page, 'fader.mute', 'f1', true)
    await page.waitForTimeout(700)
    await expect(panel.level('f1')).toBeFocused()
    await expect(panel.level('f1')).toHaveValue('-3')
    await panel.level('f1').press('Enter')
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    await expect(panel.channel('f1')).toHaveCount(0)
    expect(await panel.coreLevel('f1')).toBe(-3)
  })
})
