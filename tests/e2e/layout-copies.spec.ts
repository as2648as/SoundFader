/** 收合側欄的「展開時保留在側欄」，以及排法替展開的群組另外放一份折疊後的樣子。 */
import type { Page } from '@playwright/test'
import type { Result } from '../../ui/layout-plugins/api.ts'
import { openWithHooks } from './fake-layouts.ts'
import { arranged, card, drag, expect, findProblems, grip, openLayouts, overview, places, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const GROUPS = ['dac', 'win', 'vmic', 'phone']
/** 展開的群組留在側欄的那一格。 */
const copy = (page: Page, id: string) => page.locator(`[data-copy=${id}]`)
const useSide = (page: Page, options: Record<string, string | boolean> = {}) =>
  page.evaluate((more) => window.useLayout('side', { keepOpen: true, ...more }), options)
const foldAll = (page: Page) => page.evaluate((all) => window.panel.setFolded(all, true), GROUPS)
/** 側欄每一格的位置，不論目前是展開還是收合。 */
const listed = async (page: Page) => {
  await arranged(page)
  return page.locator('.card.line').evaluateAll((all) =>
    all.map((one) => {
      const { dataset, offsetLeft, offsetTop, offsetWidth, offsetHeight } = one as HTMLElement
      return [dataset.copy ?? dataset.group, offsetLeft, offsetTop, offsetWidth, offsetHeight]
    }),
  )
}

for (const direction of ['vertical', 'horizontal'] as const) {
  for (const side of ['left', 'right'] as const) {
    for (const [width, height] of [[1180, 800], [620, 560], [400, 700]] as const) {
      test(`${width}×${height} ${direction} 側欄在 ${side}_逐一展開時側欄的順序與位置不變，展開的在旁邊`, async ({ page }) => {
        await page.setViewportSize({ width, height })
        await useSide(page, { direction, side })
        await foldAll(page)
        const all = await listed(page)
        expect(all.map(([id]) => id)).toEqual(GROUPS)
        for (const id of ['win', 'phone', 'dac', 'vmic']) {
          await card(page, id).getByRole('heading').click()
          await expect(copy(page, id)).toBeVisible()
          expect(await listed(page), `展開 ${id}`).toEqual(all)
          await expect(card(page, id)).toHaveAttribute('data-form', direction === 'vertical' ? 'strips' : 'rows')
          expect(await findProblems(page), `展開 ${id}`).toEqual([])
        }
      })
    }
  }
}

test('關閉選項_展開的群組離開側欄；在面板打開後列回來', async ({ page }) => {
  await overview(page, 'horizontal')
  await page.evaluate(() => window.useLayout('side'))
  await foldAll(page)
  await card(page, 'win').getByRole('heading').click()
  expect((await listed(page)).map(([id]) => id)).toEqual(['dac', 'vmic', 'phone'])
  const popup = await openLayouts(page)
  await popup.getByRole('checkbox', { name: '展開時保留在側欄' }).check()
  await expect(copy(page, 'win')).toBeVisible()
  expect((await listed(page)).map(([id]) => id)).toEqual(GROUPS)
})

test('點側欄那一格或主要區域的標題_都能收合；用鍵盤從側欄收合與展開時焦點留在同一個箭頭', async ({ page }) => {
  await useSide(page)
  await foldAll(page)
  const arrow = page.getByRole('button', { name: /^螢幕：(展開|折疊)群組 \(/ })
  await expect(arrow).toHaveAttribute('aria-expanded', 'false')
  await arrow.press('Enter')
  await expect(copy(page, 'win')).toBeVisible()
  await expect(arrow).toHaveAttribute('aria-expanded', 'true')
  await expect(arrow).toBeFocused()
  await arrow.press('Enter')
  await expect(copy(page, 'win')).toHaveCount(0)
  await expect(card(page, 'win')).toHaveAttribute('data-form', 'line')
  await expect(arrow).toBeFocused()
  for (const place of [copy, card]) {
    await arrow.press('Enter')
    await expect(copy(page, 'win')).toBeVisible()
    await place(page, 'win').getByRole('heading').click()
    await expect(copy(page, 'win')).toHaveCount(0)
  }
})

test('總輸出在兩邊是同一個_音量與靜音操作任一邊，另一邊同步', async ({ panel, page }) => {
  await useSide(page, { direction: 'vertical' })
  await arranged(page)
  const [own, main] = [copy(page, 'dac'), panel.channel('dac')]
  await own.getByRole('slider').press('ArrowDown')
  await expect(main.getByRole('textbox')).toHaveValue('-1.0')
  await main.getByRole('slider').press('ArrowDown')
  await expect(own.getByRole('textbox')).toHaveValue('-2.0')
  await own.getByRole('button', { name: '靜音' }).click()
  await expect(main.getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
  await main.getByRole('button', { name: '靜音' }).click()
  await expect(own.getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'false')
  expect(await panel.coreLevel('dac')).toBe(-2)
})

test('螢幕閱讀器與 Tab_兩份的名稱不同，側欄那一格說明已展開，焦點依輸出的順序', async ({ page }) => {
  await useSide(page)
  await page.evaluate(() => window.panel.setFolded(['win', 'phone'], true))
  await arranged(page)
  await expect(page.getByRole('region', { name: 'Topping DAC (已展開)', exact: true })).toHaveCount(1)
  await expect(page.getByRole('region', { name: 'Topping DAC', exact: true })).toHaveCount(1)
  await expect(page.getByRole('region', { name: '螢幕 (已展開)' })).toHaveCount(0)
  await copy(page, 'dac').locator('[aria-expanded]').focus()
  const visited: string[] = []
  for (let presses = 0; presses < 80; presses++) {
    const name = await page.evaluate(() => document.activeElement?.closest('.card')?.ariaLabel ?? null)
    if (name === null) break
    if (visited.at(-1) !== name) visited.push(name)
    await page.keyboard.press('Tab')
  }
  expect(visited).toEqual(['Topping DAC (已展開)', 'Topping DAC', '螢幕', '虛擬麥克風 (已展開)', '虛擬麥克風', '手機'])
})

test('從訊息跳到推桿_捲到主要區域裡的那一支；在側欄那一格按右鍵是同一個群組的選單', async ({ panel, page }) => {
  await page.setViewportSize({ width: 620, height: 520 })
  await page.evaluate(() => window.fakeCore.propose())
  await page.getByRole('button', { name: '同意' }).click()
  await useSide(page)
  await foldAll(page)
  await page.getByRole('button', { name: /虛擬麥克風/ }).last().click()
  await expect(panel.channel('ai')).toBeInViewport({ ratio: 1 })
  await expect(copy(page, 'vmic')).toBeVisible()
  await copy(page, 'vmic').getByRole('heading').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '折疊群組' })).toBeVisible()
  await page.getByRole('menuitem', { name: '折疊群組' }).click()
  await expect(copy(page, 'vmic')).toHaveCount(0)
})

test('編輯版面_在側欄拖曳展開的群組可以換順序，兩份一起移動；按 Esc 回到原位，圓點也能用方向鍵', async ({ panel, page }) => {
  await useSide(page)
  await page.evaluate(() => window.panel.setFolded(['win', 'vmic'], true))
  await panel.startEditing()
  const order = async () => (await panel.core()).groupOrder
  const start = await listed(page)
  const before = await places(page)
  const handle = copy(page, 'phone').locator('[data-group-grip]')
  const up = Number(start[0][2]) - Number(start[3][2])
  const from = (await copy(page, 'phone').boundingBox())!
  await drag(page, handle, 0, up)
  const at = (await copy(page, 'phone').boundingBox())!
  // 跟著滑鼠
  expect([at.x, at.y].map(Math.round)).toEqual([from.x, from.y + up].map(Math.round))
  await expect(copy(page, 'phone')).toHaveCSS('pointer-events', 'none')
  await expect(card(page, 'phone')).not.toHaveCSS('pointer-events', 'none')
  await page.keyboard.press('Escape')
  await page.mouse.up()
  await expect.poll(() => listed(page)).toEqual(start)
  expect(await order()).toEqual(GROUPS)
  await drag(page, handle, 0, up)
  await page.mouse.up()
  await expect.poll(order).toEqual(['phone', 'dac', 'win', 'vmic'])
  expect((await listed(page)).map(([id]) => id)).toEqual(['phone', 'dac', 'win', 'vmic'])
  expect(await findProblems(page)).toEqual([])
  await handle.press('ArrowDown')
  await expect.poll(order).toEqual(['dac', 'phone', 'win', 'vmic'])
  await expect(handle).toBeFocused()
  await page.keyboard.press('Control+z')
  await page.keyboard.press('Control+z')
  await expect.poll(() => places(page)).toEqual(before)
  // 主要區域的標題也能拖
  await drag(page, grip(page, 'phone'), before.dac.x - before.phone.x, before.dac.y - before.phone.y)
  await page.mouse.up()
  await expect.poll(order).toEqual(['phone', 'dac', 'win', 'vmic'])
})

test('和「全部收合時填滿空間」同時打開_全部收合才填滿，展開任何一組就回到側欄', async ({ page }) => {
  await useSide(page, { fillWhenFolded: true })
  await foldAll(page)
  await arranged(page)
  await expect(page.locator('.card.line')).toHaveCount(0)
  await card(page, 'win').getByRole('heading').click()
  await expect(copy(page, 'win')).toBeVisible()
  expect((await listed(page)).map(([id]) => id)).toEqual(GROUPS)
  await card(page, 'win').getByRole('heading').click()
  await expect(page.locator('.card.line')).toHaveCount(0)
})

/** 在最下面替「螢幕」另外放一份。 */
function finish({ height, boxes }: Result): Result {
  if (boxes.win.form === 'line') return { height, boxes }
  return { height: height + 200, boxes, copies: { win: { x: 0, y: height, width: 400, height: 200, form: 'rows' } } }
}

test('外部排法也能另外放一份_畫面標示已展開，換成沒有使用的排法後消失', async ({ page }) => {
  await openWithHooks(page, 'horizontal', `{ finish: ${finish}, edit: { move: 'free' }, change: () => ({}) }`)
  await expect(page.getByRole('region', { name: '螢幕 (已展開)' })).toBeVisible()
  expect(await findProblems(page)).toEqual([])
  // 副本放在哪裡由排法決定，不能自由移動
  await page.evaluate(() => window.panel.editor.enter())
  await expect(grip(page, 'win')).toHaveCount(1)
  await expect(copy(page, 'win').locator('[data-group-grip]')).toHaveCount(0)
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/fill' }))
  await expect(copy(page, 'win')).toHaveCount(0)
})
