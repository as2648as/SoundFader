/** 內建的「靠左貼齊」橫向自動：排成一欄、捲動與換順序。只看計算的部分在 plugins/layouts/layouts.test.ts。 */
import type { Page } from '@playwright/test'
import { arranged, card, chooseLayout, drag, expect, findProblems, grip, overview, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 520 } })

const order = (page: Page) => page.evaluate(() => window.panel.groups.map(({ id }) => id))
const foldAll = (page: Page) => page.evaluate(() => window.panel.setFolded(window.panel.groups.map(({ id }) => id), true))

/** 由上往下的群組；不在同一欄或沒有緊接著時拋出錯誤。 */
async function column(page: Page): Promise<string[]> {
  await arranged(page)
  return page.evaluate(() => {
    const cards = [...document.querySelectorAll<HTMLElement>('.card')].sort((a, b) => a.offsetTop - b.offsetTop)
    cards.forEach((one, index) => {
      const previous = cards[index - 1]
      const top = previous ? previous.offsetTop + previous.offsetHeight + 10 : 0
      if (one.offsetLeft !== cards[0].offsetLeft || Math.abs(one.offsetTop - top) > 1) throw new Error(`${one.dataset.group} 沒有接在同一欄`)
    })
    return cards.map((one) => one.dataset.group!)
  })
}

test.beforeEach(async ({ page }) => {
  await page.evaluate(() => window.fakeCore.addManyOutputs())
  await overview(page, 'horizontal')
  await chooseLayout(page, 'pack')
})

for (const folded of [false, true]) {
  test(`十二組全部${folded ? '收合' : '展開'}_排成一欄，用滾輪捲到最後一組，途中經過推桿也不改變音量`, async ({ page }) => {
    if (folded) await foldAll(page)
    const groups = await order(page)
    expect(groups).toHaveLength(12)
    expect(await column(page)).toEqual(groups)
    expect(await findProblems(page)).toEqual([])

    const levels = () =>
      page.evaluate(async () => Object.values((await window.fakeCore.request('state.get', {})).faders).map(({ id, db }) => [id, db]))
    const before = await levels()
    const last = card(page, groups[11])
    await expect(last).not.toBeInViewport()
    // 滑鼠停在推桿會經過的位置；時間由測試推進，不受電腦快慢影響
    const start = (await card(page, groups[0]).getByRole('heading').boundingBox())!
    const { x, width } = (await card(page, groups[0]).getByRole('slider').first().boundingBox())!
    const mouse = { x: x + width / 2, y: start.y + start.height / 2 }
    await page.mouse.move(mouse.x, mouse.y)
    await page.clock.install()
    await page.clock.pauseAt(Date.now() + 1000)
    const scroll = () => page.locator('.view').evaluate(({ scrollTop, scrollHeight, clientHeight }) => ({ top: scrollTop, end: scrollHeight - clientHeight }))
    let crossed = 0
    for (let { top, end } = await scroll(); top < end - 1; { top } = await scroll()) {
      await page.mouse.wheel(0, 60)
      await expect.poll(async () => (await scroll()).top).toBeGreaterThanOrEqual(Math.min(top + 60, end) - 1)
      if (await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)!.closest('[role=slider]') !== null, mouse)) crossed++
    }
    expect(crossed).toBeGreaterThan(0)
    await expect(last).toBeInViewport({ ratio: 1 })
    expect(await levels()).toEqual(before)
  })
}

test('編輯版面_十二組排成一欄時可以拖曳與用方向鍵換順序', async ({ page, panel }) => {
  await foldAll(page)
  await panel.startEditing()
  const [first, second, third, ...rest] = await order(page)
  expect(await column(page)).toEqual([first, second, third, ...rest])
  const top = (id: string) => card(page, id).evaluate((one: HTMLElement) => one.offsetTop)
  await drag(page, grip(page, third), 0, (await top(first)) - (await top(third)))
  await page.mouse.up()
  const saved = async () => (await panel.core()).groupOrder
  await expect.poll(saved).toEqual([third, first, second, ...rest])
  expect(await column(page)).toEqual([third, first, second, ...rest])
  await grip(page, third).press('ArrowDown')
  await expect.poll(saved).toEqual([first, third, second, ...rest])
  expect(await column(page)).toEqual([first, third, second, ...rest])
  await grip(page, third).press('ArrowUp')
  await expect.poll(saved).toEqual([third, first, second, ...rest])
})
