/** 內建的「收合側欄」：逐一折疊、說明、面板與編輯。只看計算的部分在 plugins/layouts/layouts.test.ts。 */
import type { Page } from '@playwright/test'
import { card, chooseLayout, drag, expect, findProblems, grip, layoutsPopup, openLayouts, overview, places, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const GROUPS = ['dac', 'win', 'vmic', 'phone']
const note = (page: Page) => page.getByRole('paragraph').filter({ hasText: '展開到這裡' })
const toggle = (page: Page, id: string) => card(page, id).getByRole('heading').click()
const foldAll = (page: Page) => page.evaluate((all) => window.panel.setFolded(all, true), GROUPS)

/** 說明的文字哪裡看不到：超出畫面，或蓋到群組。 */
const hiddenNote = (page: Page) =>
  note(page).evaluate((element) => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const text = range.getBoundingClientRect()
    const view = document.querySelector('.view')!.getBoundingClientRect()
    const problems = text.top < view.top || text.bottom > view.bottom || text.left < view.left || text.right > view.right ? ['超出畫面'] : []
    for (const one of document.querySelectorAll('.card')) {
      const box = one.getBoundingClientRect()
      if (text.left < box.right && box.left < text.right && text.top < box.bottom && box.top < text.bottom) problems.push(`蓋到 ${one.getAttribute('data-group')}`)
    }
    return problems
  })

for (const direction of ['vertical', 'horizontal'] as const) {
  for (const style of ['inside', 'knob']) {
    // 最小的視窗側欄在上面，四組放完後下面剩不到兩行
    for (const [width, height, text] of [
      [1180, 800, '點左側的群組，展開到這裡'],
      [620, 428, '點左側的群組，展開到這裡'],
      [400, 700, '點上方的群組，展開到這裡'],
      [400, 428, null],
    ] as const) {
      test(`${width}×${height} ${direction} ${style}_逐一折疊時已在側欄的不動，全部折疊才出現說明，展開後消失`, async ({ page }) => {
        await page.setViewportSize({ width, height })
        await overview(page, direction)
        await page.evaluate((to) => window.useStyle(to), style)
        await chooseLayout(page, 'side')
        const folded: Record<string, { x: number; y: number; width: number; height: number }> = {}
        for (const id of GROUPS) {
          await expect(note(page)).toHaveCount(0)
          await toggle(page, id)
          await expect(card(page, id)).toHaveAttribute('data-form', 'line')
          const now = await places(page)
          expect(now, `折疊 ${id}`).toMatchObject(folded)
          folded[id] = now[id]
          expect(await findProblems(page), `折疊 ${id}`).toEqual([])
        }
        if (text === null) await expect(note(page)).toHaveCount(0)
        else {
          await expect(note(page)).toHaveText(text)
          expect(await hiddenNote(page)).toEqual([])
        }
        const last = folded.phone
        delete folded.phone
        await toggle(page, 'phone')
        await expect(card(page, 'phone')).not.toHaveAttribute('data-folded')
        expect(await places(page)).toMatchObject(folded)
        await expect(note(page)).toHaveCount(0)
        // 展開中間的一組時，後面的只往上補位
        await toggle(page, 'phone')
        await toggle(page, 'vmic')
        await expect(card(page, 'vmic')).not.toHaveAttribute('data-folded')
        const { dac, win, phone } = await places(page)
        expect({ dac, win, phone }).toEqual({ dac: folded.dac, win: folded.win, phone: { ...last, x: folded.vmic.x, y: folded.vmic.y } })
        expect(await findProblems(page)).toEqual([])
      })
    }
  }
}

test('十二組全部折疊_側欄比畫面高時，說明不用捲動就看得到', async ({ page }) => {
  await page.setViewportSize({ width: 620, height: 428 })
  await overview(page, 'vertical')
  await chooseLayout(page, 'side')
  await page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.setFolded(window.panel.groups.map(({ id }) => id), true)
  })
  await expect(note(page)).toBeVisible()
  expect(await findProblems(page)).toEqual([])
  const { scrolls, top } = await page.evaluate(() => {
    const view = document.querySelector('.view')!
    return { scrolls: view.scrollHeight > view.clientHeight * 2, top: view.scrollTop }
  })
  expect([scrolls, top]).toEqual([true, 0])
  expect(await hiddenNote(page)).toEqual([])
})

for (const [width, height] of [[1180, 800], [620, 428], [400, 428]] as const) {
  test(`${width}×${height} 只用鍵盤選收合側欄並改到右側_面板不超出畫面，說明跟著改`, async ({ page, panel }) => {
    await page.setViewportSize({ width, height })
    await overview(page, 'vertical')
    await foldAll(page)
    await page.locator('[data-opens=layout]').press('Enter')
    const popup = layoutsPopup(page)
    const focusTo = async (name: string) => {
      const button = popup.getByRole('button', { name, exact: true })
      for (let presses = 0; presses < 30 && !(await button.evaluate((one) => one === document.activeElement)); presses++) await page.keyboard.press('Tab')
      await expect(button).toBeFocused()
      await expect(button).toBeInViewport({ ratio: 1 })
      return button
    }
    await popup.getByRole('button', { name: '靠左貼齊', exact: true }).focus()
    const choice = await focusTo('收合側欄')
    await page.keyboard.press('Enter')
    await expect(choice).toHaveAttribute('aria-pressed', 'true')
    await expect(popup).toBeInViewport({ ratio: 1 })
    await focusTo('右側')
    await page.keyboard.press('Space')
    const { layout, layoutOptions } = (await panel.core()).settings
    expect([layout, layoutOptions['soundfader.layouts/side']]).toEqual(['soundfader.layouts/side', { direction: 'vertical', side: 'right' }])
    // 視窗太窄時側欄在上面，左右沒有差別
    if (width > 400) await expect(note(page)).toHaveText('點右側的群組，展開到這裡')
    expect(await findProblems(page)).toEqual([])
  })
}

test('在面板打開「全部收合時填滿空間」_全部折疊時改成填滿，展開一組又回到側欄，沒有說明', async ({ page }) => {
  await overview(page, 'horizontal')
  await chooseLayout(page, 'side')
  await foldAll(page)
  await expect(note(page)).toBeVisible()
  const beside = await places(page)
  const popup = await openLayouts(page)
  await popup.getByRole('checkbox', { name: '全部收合時填滿空間' }).check()
  await expect(note(page)).toHaveCount(0)
  const filled = await places(page)
  expect(filled.win.x).toBeGreaterThan(beside.win.x)
  expect(filled.dac.width).toBeGreaterThan(beside.dac.width)
  expect(await findProblems(page)).toEqual([])
  await page.keyboard.press('Escape')
  await toggle(page, 'phone')
  const { dac, win, vmic } = await places(page)
  expect({ dac, win, vmic }).toEqual({ dac: beside.dac, win: beside.win, vmic: beside.vmic })
})

test('編輯版面_側欄裡可以拖曳與用方向鍵換順序，逐步復原後回到原位', async ({ page, panel }) => {
  await overview(page, 'horizontal')
  await chooseLayout(page, 'side')
  await foldAll(page)
  await panel.startEditing()
  const start = await places(page)
  await expect(note(page)).toBeVisible()
  await drag(page, grip(page, 'phone'), 0, start.dac.y - start.phone.y)
  await page.mouse.up()
  const order = async () => (await panel.core()).groupOrder
  await expect.poll(order).toEqual(['phone', 'dac', 'win', 'vmic'])
  const moved = await places(page)
  expect([moved.phone, moved.dac]).toEqual([start.dac, start.win])
  await grip(page, 'phone').press('ArrowDown')
  await expect.poll(order).toEqual(['dac', 'phone', 'win', 'vmic'])
  await page.keyboard.press('Control+z')
  await expect.poll(() => places(page)).toEqual(moved)
  await page.keyboard.press('Control+z')
  await expect.poll(() => places(page)).toEqual(start)
  expect(await order()).toEqual(GROUPS)
})
