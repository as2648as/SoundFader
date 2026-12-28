/** 內建的「自由網格」：滑鼠、鍵盤、折疊與存檔。只看計算的部分在 plugins/layouts/grid/grid.test.ts。 */
import type { Page } from '@playwright/test'
import { arranged, card, chooseLayout, drag, expect, findProblems, grip, overview, places, recordRequests, saves, test } from './fixtures.ts'
import { openPanel } from './setup.ts'

// 高到不會捲動，拖曳的距離才等於滑鼠的距離
test.use({ viewport: { width: 1180, height: 1500 } })

/** 內容區寬 1140：一欄 (1140 + 10) / 12，一列 38 + 10。 */
const COLUMN = 1150 / 12
const ROW = 48

const ID = 'soundfader.layouts/grid'
/** 這種排法替各群組與整個排法存的內容。 */
const stored = (page: Page) =>
  page.evaluate(async (id) => {
    const { groups, layoutShared } = await window.fakeCore.request('state.get', {})
    return { data: Object.fromEntries(Object.entries(groups).map(([group, { layoutData }]) => [group, layoutData[id] ?? null])), shared: layoutShared[id] ?? null }
  }, ID)
const fold = (page: Page, id: string) => card(page, id).getByRole('heading').click()

test.beforeEach(async ({ panel, page }) => {
  await overview(page, 'horizontal')
  await chooseLayout(page, 'grid')
  await panel.startEditing()
  await arranged(page)
})

test('第一次使用_依順序緊密排好，不存檔', async ({ page }) => {
  const { dac, win, vmic, phone } = await places(page)
  expect([dac, win, vmic].map(({ x, y }) => [Math.round(x / COLUMN), y])).toEqual([[0, 0], [4, 0], [8, 0]])
  expect([phone.x, phone.y]).toEqual([vmic.x, 5 * ROW])
  expect(await stored(page)).toEqual({ data: { dac: null, win: null, vmic: null, phone: null }, shared: null })
  expect(await findProblems(page)).toEqual([])
})

test('拖曳_途中預覽並標出位置，放開後只存一次；還原那一次就回到原位', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  const old = JSON.stringify({ layout: ID, ...(await stored(page)) })
  await drag(page, grip(page, 'phone'), -4 * COLUMN - 20, 5 * ROW + 15)
  const drop = await page.locator('[data-drop]').evaluate((one: HTMLElement) => ({ x: one.offsetLeft, y: one.offsetTop }))
  expect([Math.round(drop.x / COLUMN), drop.y]).toEqual([4, 10 * ROW])
  expect(await saves(sent)).toEqual([])
  await page.mouse.up()
  await expect.poll(() => saves(sent)).toEqual(['group.arrange'])
  const after = await places(page)
  expect(after).toEqual({ ...before, phone: { ...before.phone, ...drop } })
  expect(await findProblems(page)).toEqual([])

  await page.evaluate((change) => window.fakeCore.request('group.arrange', JSON.parse(change)), old)
  expect(await places(page)).toEqual(before)
})

test('拖到另一個群組上_兩個對調；按 Esc 取消', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  await drag(page, grip(page, 'win'), -4 * COLUMN, 0)
  expect((await places(page)).dac).toEqual({ ...before.dac, x: before.win.x })
  await page.keyboard.press('Escape')
  await page.mouse.up()
  expect(await places(page)).toEqual(before)
  expect(await saves(sent)).toEqual([])
  await drag(page, grip(page, 'win'), -4 * COLUMN, 0)
  await page.mouse.up()
  const { dac, win } = await places(page)
  expect([dac.x, win.x]).toEqual([before.win.x, before.dac.x])
})

test('拖曳右下角_對齊格線且不超過上限，擋到的往下讓', async ({ page }) => {
  const before = await places(page)
  const corner = card(page, 'dac').locator('[data-resize]')
  await drag(page, corner, COLUMN + 10, ROW + 5)
  await page.mouse.up()
  const once = await places(page)
  expect([once.dac.width - before.dac.width, once.dac.height - before.dac.height]).toEqual([96, ROW])
  expect(once.win.y).toBe(8 * ROW)
  expect(once.vmic).toEqual(before.vmic)
  await drag(page, corner, 600, 500)
  await page.mouse.up()
  const most = await places(page)
  expect(most.dac.width).toBeLessThanOrEqual(560)
  expect(most.dac.height).toBeLessThan(8 * ROW + 60)
  expect(await findProblems(page)).toEqual([])
})

test('鍵盤移動與縮放_每按一次存一次，焦點留在圓點', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  await grip(page, 'phone').focus()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Shift+ArrowDown')
  await expect.poll(() => saves(sent)).toHaveLength(3)
  const { phone } = await places(page)
  expect([Math.round(phone.x / COLUMN), phone.y, phone.height]).toEqual([7, 6 * ROW, before.phone.height + ROW])
  await expect(grip(page, 'phone')).toBeFocused()
  expect(await findProblems(page)).toEqual([])
})

test('折疊、展開與換方向_緊貼的靠回來，留空的不動，還原後回到使用者排的位置', async ({ page }) => {
  // 留一格空位
  await drag(page, grip(page, 'phone'), 0, ROW)
  await page.mouse.up()
  await drag(page, grip(page, 'phone'), -8 * COLUMN, 2 * ROW)
  await page.mouse.up()
  const before = await places(page)
  expect(before.phone.y).toBe(8 * ROW)
  const kept = await stored(page)

  await fold(page, 'dac')
  // 沒有緊貼，所以留在原位
  expect((await places(page)).phone).toEqual(before.phone)
  await fold(page, 'dac')
  expect(await places(page)).toEqual(before)
  expect(await stored(page)).toEqual(kept)

  await grip(page, 'phone').press('ArrowUp')
  const touching = await places(page)
  expect(touching.phone.y).toBe(7 * ROW)
  await fold(page, 'dac')
  expect((await places(page)).phone.y).toBe(2 * ROW)
  await fold(page, 'dac')
  expect(await places(page)).toEqual(touching)

  const turn = card(page, 'vmic').getByRole('button', { name: /方向 \(/ })
  await turn.click()
  await expect(card(page, 'vmic')).toHaveAttribute('data-form', 'strips')
  await expect(card(page, 'dac')).toHaveAttribute('data-form', 'rows')
  expect(await findProblems(page)).toEqual([])
  await turn.click()
  expect(await places(page)).toEqual(touching)
})

test('直向與橫向各記一份，視窗變窄再放寬後恢復，重新開始只清掉目前的方向', async ({ page }) => {
  const first = await places(page)
  await grip(page, 'phone').press('ArrowDown')
  const horizontal = await places(page)
  await overview(page, 'vertical')
  const vertical = await places(page)
  await grip(page, 'dac').press('ArrowDown')
  expect(await places(page)).not.toEqual(vertical)
  await overview(page, 'horizontal')
  expect(await places(page)).toEqual(horizontal)

  const kept = await stored(page)
  for (const width of [620, 420]) {
    await page.setViewportSize({ width, height: 1500 })
    expect(await findProblems(page)).toEqual([])
  }
  await page.setViewportSize({ width: 1180, height: 1500 })
  expect(await places(page)).toEqual(horizontal)
  expect(await stored(page)).toEqual(kept)

  await page.getByRole('button', { name: '總覽排法' }).click()
  await page.getByRole('button', { name: '重新開始排列' }).click()
  await page.keyboard.press('Escape')
  expect(await places(page)).toEqual(first)
  await overview(page, 'vertical')
  expect(await places(page)).not.toEqual(vertical)
})

test('編輯時視窗太窄_不能移動與縮放並說明原因，仍可換方向，放寬後恢復', async ({ page }) => {
  await grip(page, 'phone').press('ArrowDown')
  const before = await places(page)
  const reason = page.locator('[data-locked]')
  await expect(reason).toHaveCount(0)

  await page.setViewportSize({ width: 500, height: 1500 })
  await expect(reason).toHaveText('視窗太窄，暫時依序往下排')
  await expect(page.locator('[data-group-grip], .card [data-resize], [data-guides]')).toHaveCount(0)
  expect(await findProblems(page)).toEqual([])
  const [note, first] = [(await reason.boundingBox())!, (await card(page, 'dac').boundingBox())!]
  expect(note.y + note.height).toBeLessThanOrEqual(first.y)
  // 拖曳標題沒有作用
  const sent = await recordRequests(page)
  await drag(page, card(page, 'vmic').getByRole('heading'), 0, 300)
  await page.mouse.up()
  expect(await saves(sent)).not.toContain('group.arrange')

  const turn = card(page, 'vmic').getByRole('button', { name: /方向 \(/ })
  await turn.click()
  await expect(card(page, 'vmic')).toHaveAttribute('data-form', 'strips')
  await turn.click()
  await page.evaluate(() => window.panel.updateSettings({ language: 'en' }))
  await expect(reason).toHaveText(/too narrow/)

  await page.getByRole('button', { name: 'Done' }).click()
  await expect(reason).toHaveCount(0)
  await page.evaluate(() => window.panel.editor.enter())
  await page.setViewportSize({ width: 1180, height: 1500 })
  await expect(grip(page, 'phone')).toBeVisible()
  await expect(reason).toHaveCount(0)
  expect(await places(page)).toEqual(before)
})

test('用存檔的內容重新開啟_位置與大小相同', async ({ page }) => {
  await drag(page, grip(page, 'phone'), -4 * COLUMN, 5 * ROW)
  await page.mouse.up()
  await grip(page, 'dac').press('Shift+ArrowDown')
  const before = await places(page)
  // 和存檔一樣轉成文字
  const saved = JSON.stringify({ layout: ID, ...(await stored(page)) })
  await openPanel(page)
  await overview(page, 'horizontal')
  await chooseLayout(page, 'grid')
  await page.evaluate((change) => window.fakeCore.request('group.arrange', JSON.parse(change)), saved)
  expect(await places(page)).toEqual(before)
})
