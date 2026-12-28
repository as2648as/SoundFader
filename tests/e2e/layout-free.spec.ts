/**
 * 自由移動與縮放：用 docs/layout-plugins-free.md 的範例，從外部插件載入。
 * 寫排法的人只看得到文件，所以文件的範例要能完整操作。
 */
import type { Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { openWithExternal } from './fake-layouts.ts'
import { arranged, card, expect, findProblems, overview, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 1700 } })

const ALL = ['dac', 'win', 'vmic', 'phone']
const text = readFileSync(path.join(import.meta.dirname, '../../docs/layout-plugins-free.md'), 'utf8')
const example = /```js\r?\n([\s\S]*?)```/.exec(text)![1].replace('export default', 'window.externalLayouts =')

const grip = (page: Page, id: string) => card(page, id).locator('[data-group-grip]')
/** 各群組在內容區的位置與大小。 */
async function places(page: Page) {
  await arranged(page)
  const all = await Promise.all(
    ALL.map((id) => card(page, id).evaluate((one: HTMLElement) => ({ x: one.offsetLeft, y: one.offsetTop, width: one.offsetWidth, height: one.offsetHeight }))),
  )
  return Object.fromEntries(ALL.map((id, index) => [id, all[index]]))
}
const saves = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => method.startsWith('group.')).map(({ method }) => method)

/** 按住一個位置移動；不放開。 */
async function drag(page: Page, target: ReturnType<typeof grip>, dx: number, dy: number) {
  const box = (await target.boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 3 })
  await page.mouse.move(x + dx, y + dy, { steps: 3 })
  await arranged(page)
}

test.beforeEach(async ({ panel, page }) => {
  await openWithExternal(page, example, 'board')
  await overview(page, 'horizontal')
  await panel.startEditing()
  await arranged(page)
})

test('滑鼠移動、縮放、換方向與重新開始_途中只有預覽，每次只存一次', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  // 縮成一半寬，空出右邊
  await drag(page, card(page, 'win').locator('[data-resize]'), -before.win.width / 2, 0)
  expect(await saves(sent)).toEqual([])
  const preview = await places(page)
  await page.mouse.up()
  await expect.poll(() => saves(sent)).toEqual(['group.arrange'])
  expect(await places(page)).toEqual(preview)
  expect(preview.win.width).toBe((before.win.width - 10) / 2)

  // 移到第一組的位置，第一組往下讓
  await drag(page, grip(page, 'win'), 0, -before.win.y)
  const drop = await page.locator('[data-drop]').evaluate((one: HTMLElement) => ({ x: one.offsetLeft, y: one.offsetTop }))
  expect(drop).toEqual({ x: 0, y: 0 })
  expect(await saves(sent)).toHaveLength(1)
  await page.mouse.up()
  await expect.poll(() => saves(sent)).toHaveLength(2)
  const moved = await places(page)
  expect(moved.win).toMatchObject(drop)
  expect(moved.dac.y).toBe(moved.win.height + 10)

  await card(page, 'win').getByRole('button', { name: /方向 \(/ }).click()
  await expect(card(page, 'win')).toHaveAttribute('data-form', 'strips')
  await expect.poll(() => saves(sent)).toHaveLength(3)
  expect(await findProblems(page)).toEqual([])
  await page.getByRole('button', { name: '總覽排法' }).click()
  await page.getByRole('button', { name: '重新開始排列' }).click()
  await expect.poll(() => saves(sent)).toHaveLength(4)
  expect(await places(page)).toEqual(before)
})

test('拖曳途中經過其他群組_離開後它們回到原位', async ({ page }) => {
  const before = await places(page)
  await drag(page, grip(page, 'phone'), 0, -900)
  expect((await places(page)).dac.y).toBeGreaterThan(before.dac.y)
  const { x, y } = (await grip(page, 'phone').boundingBox())!
  await page.mouse.move(x + 5, y + 900, { steps: 3 })
  const { phone: _, ...others } = await places(page)
  const { phone: __, ...expected } = before
  expect(others).toEqual(expected)
  await page.mouse.up()
})

test('拖曳中按 Esc_回到原位且不存檔', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  await drag(page, grip(page, 'phone'), 0, -900)
  expect(await places(page)).not.toEqual(before)
  await page.keyboard.press('Escape')
  await page.mouse.up()
  expect(await places(page)).toEqual(before)
  expect(await saves(sent)).toEqual([])
})

test('格線_和放好的群組對齊', async ({ page }) => {
  await drag(page, card(page, 'win').locator('[data-resize]'), -700, 0)
  await page.mouse.up()
  await drag(page, grip(page, 'win'), 300, 0)
  await page.mouse.up()
  const { win } = await places(page)
  const pitch = await page.locator('[data-guides]').evaluate((one: HTMLElement) => {
    // 每一格的寬與高：欄與列之間都隔著 10px
    const [across, down] = getComputedStyle(one).backgroundSize.split(/ (?=[\d.]+px$)/)
    const probe = one.parentElement!.appendChild(document.createElement('div'))
    Object.assign(probe.style, { position: 'absolute', width: across })
    const width = probe.getBoundingClientRect().width
    probe.remove()
    return { width, height: parseFloat(down) }
  })
  expect(pitch.height).toBe(50)
  const columns = win.x / pitch.width
  expect(Math.round(columns)).toBeGreaterThan(0)
  expect(Math.abs(columns - Math.round(columns)) * pitch.width).toBeLessThan(1)
  const end = (win.x + win.width + 10) / pitch.width
  expect(Math.abs(end - Math.round(end)) * pitch.width).toBeLessThan(1)
})

test('方向鍵_跨過擋住的群組，Shift 調整大小，每按一次存一次', async ({ page }) => {
  const sent = await recordRequests(page)
  const before = await places(page)
  await grip(page, 'win').focus()
  await page.keyboard.press('ArrowUp')
  await expect.poll(async () => (await places(page)).win.y).toBe(0)
  await page.keyboard.press('Shift+ArrowLeft')
  await page.keyboard.press('ArrowRight')
  await expect.poll(() => saves(sent)).toHaveLength(3)
  const after = await places(page)
  expect(after.win.x).toBeGreaterThan(0)
  expect(after.win.width).toBeLessThan(before.win.width)
  expect(after.dac.y).toBeGreaterThan(0)
  await expect(grip(page, 'win')).toBeFocused()
})

test('折疊、展開與視窗變窄再變寬_回到使用者排的位置，也不改變存的內容', async ({ page }) => {
  await drag(page, card(page, 'dac').locator('[data-resize]'), -550, 0)
  await page.mouse.up()
  await drag(page, card(page, 'win').locator('[data-resize]'), -550, 0)
  await page.mouse.up()
  // 放到第一組旁邊，另外兩組仍在下面
  await drag(page, grip(page, 'win'), 600, -300)
  await page.mouse.up()
  const before = await places(page)
  const sent = await recordRequests(page)
  const fold = (id: string) => card(page, id).getByRole('heading').click()
  await fold('dac')
  await fold('win')
  const folded = await places(page)
  expect(folded.vmic.y).toBeLessThan(before.vmic.y)
  await fold('dac')
  await fold('win')
  expect(await places(page)).toEqual(before)
  await page.setViewportSize({ width: 620, height: 1700 })
  expect(await findProblems(page)).toEqual([])
  await page.setViewportSize({ width: 1180, height: 1700 })
  expect(await places(page)).toEqual(before)
  expect(await saves(sent)).not.toContain('group.arrange')
})

test('折疊後才調整位置_展開後空隙不變', async ({ page }) => {
  const fold = (id: string) => card(page, id).getByRole('heading').click()
  await fold('dac')
  const folded = await places(page)
  await drag(page, grip(page, 'win'), 0, 100)
  await page.mouse.up()
  const moved = await places(page)
  const space = moved.win.y - moved.dac.height
  expect(space).toBeGreaterThan(folded.win.y - folded.dac.height)
  await fold('dac')
  const open = await places(page)
  expect(open.dac.height).toBeGreaterThan(moved.dac.height)
  expect(open.win.y - open.dac.height).toBe(space)
})

test('內容比視窗高時拖曳_捲動後仍放在滑鼠的位置', async ({ page }) => {
  await page.setViewportSize({ width: 1180, height: 700 })
  await arranged(page)
  const view = page.locator('.view')
  const from = (await grip(page, 'dac').boundingBox())!
  const area = (await view.boundingBox())!
  await page.mouse.move(from.x + 5, from.y + 5)
  await page.mouse.down()
  // 停在下緣附近會捲動
  for (let step = 0; step < 30; step++) await page.mouse.move(from.x + 5 + (step % 2), area.y + area.height - 8)
  await arranged(page)
  const scrolled = await view.evaluate((one) => one.scrollTop)
  expect(scrolled).toBeGreaterThan(100)
  await expect(card(page, 'dac')).toBeInViewport()
  const pointer = (await grip(page, 'dac').boundingBox())!
  expect(Math.abs(pointer.y + 5 - (area.y + area.height - 8))).toBeLessThan(3)
  await page.mouse.up()
  expect((await places(page)).dac.y).toBeGreaterThan(300)
  expect(await findProblems(page)).toEqual([])
})
