/** 每支推桿的最大音量，以及所有推桿共用的刻度。 */
import type { Page } from '@playwright/test'
import { expect, painted, test } from './fixtures.ts'

test.use({ viewport: { width: 1240, height: 860 } })

const field = (page: Page) => page.getByRole('complementary').getByRole('spinbutton', { name: '最大音量' })
const max = (page: Page, id: string, value: number | null) =>
  page.evaluate(([id, maxDb]) => window.fakeCore.request('fader.update', { id, maxDb }), [id, value] as const)
const outside = (page: Page, id: string, db: number) => page.evaluate(([id, db]) => window.fakeCore.change('faders', id, { db }), [id, db] as const)

/** 每支直向推桿的 0 dB 線在畫面上的高度。 */
const zeros = (page: Page) =>
  page.locator('main .zero').evaluateAll((all) => [...new Set(all.map((one) => Math.round(one.getBoundingClientRect().top)))])
const position = (page: Page, id: string) =>
  page.locator(`main [data-channel=${id}] .well`).evaluate((well) => Number((well as HTMLElement).style.getPropertyValue('--position')))

test('在側欄設定_鍵盤、輸入與拖曳都能到新的上限，超過時停住，改回預設後恢復', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await expect(field(page)).toHaveValue('12')
  await expect(panel.inspector()).not.toContainText('可能非常大聲')
  await field(page).fill('20')
  await field(page).press('Enter')
  await expect(panel.inspector()).toContainText('超過 +12 dB 可能非常大聲')
  await page.getByRole('button', { name: '完成' }).click()

  const slider = panel.channel('f1').getByRole('slider')
  await expect(slider).toHaveAttribute('aria-valuemax', '20')
  await slider.press('End')
  await expect.poll(() => panel.coreLevel('f1')).toBe(20)
  await panel.level('f1').fill('40')
  await panel.level('f1').press('Enter')
  await expect.poll(() => panel.coreLevel('f1')).toBe(20)
  await slider.press('0')
  const box = (await slider.boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width / 2, box.y - 400, { steps: 5 })
  await page.mouse.up()
  await expect.poll(() => panel.coreLevel('f1')).toBe(20)

  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('button', { name: '改回 +12 dB' }).click()
  await expect(field(page)).toHaveValue('12')
  await expect(panel.inspector().getByRole('button', { name: '改回 +12 dB' })).toHaveCount(0)
  // 不會自己把聲音調小
  expect(await panel.coreLevel('f1')).toBe(20)
})

test('超過軟體的上限_說明實際使用的值', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await field(page).fill('48')
  await field(page).press('Enter')
  await expect(panel.inspector()).toContainText('這個軟體最高 +24.0 dB，所以用 +24.0 dB。')
  await expect(panel.channel('f1').getByRole('slider')).toHaveAttribute('aria-valuemax', '24')
})

test('其中一支改成 +24_所有推桿的 0 dB 一起移動並對齊，到不了的部分變暗，換輸出時不移動', async ({ page }) => {
  await page.evaluate(() => window.useLayout('tabs'))
  const [before] = await zeros(page)
  await max(page, 'f1', 24)
  await expect.poll(async () => (await zeros(page))[0]).toBeGreaterThan(before)
  const after = await zeros(page)
  expect(after).toHaveLength(1)
  await expect(page.locator('main [data-channel=f1] .beyond')).toHaveCount(0)
  await expect(page.locator('main [data-channel=f2] .beyond')).toBeVisible()
  await page.evaluate(() => window.panel.selectGroup('phone'))
  await painted(page)
  expect(await zeros(page)).toEqual(after)
  // 隱藏的不算
  await page.evaluate(() => window.fakeCore.request('fader.update', { id: 'f1', hidden: true }))
  await expect.poll(() => zeros(page)).toEqual([before])
})

test('在軟體裡調得比上限高_照實顯示，畫面不送回去', async ({ panel, page }) => {
  await max(page, 'f2', 24)
  await outside(page, 'f1', 20)
  await expect(panel.level('f1')).toHaveValue('+20.0')
  expect(await position(page, 'f1')).toBeGreaterThan(0.9)
  expect(await panel.coreLevel('f1')).toBe(20)
  const slider = panel.channel('f1').getByRole('slider')
  await slider.press('ArrowDown')
  await expect.poll(() => panel.coreLevel('f1')).toBe(12)
})

test('刻度_推桿越矮越疏，相鄰的不會擠在一起，矮的仍有刻度', async ({ page }) => {
  await page.evaluate(() => window.useLayout('tabs'))
  const gaps = () =>
    page.locator('main [data-channel=f1] .ticks').evaluate((ticks) => {
      const { height } = ticks.getBoundingClientRect()
      const places = [...(ticks as HTMLElement).style.background.matchAll(/ ([\d.]+)% \/ 100% 1px/g)].map(([, at]) => (Number(at) / 100) * height)
      places.sort((a, b) => a - b)
      return { count: places.length, least: Math.min(...places.slice(1).map((at, index) => at - places[index])) }
    })
  const counts: number[] = []
  for (const height of [1100, 700, 480]) {
    await page.setViewportSize({ width: 1240, height })
    await painted(page)
    await expect.poll(async () => (await gaps()).least).toBeGreaterThanOrEqual(23.5)
    counts.push((await gaps()).count)
  }
  expect(counts[0]).toBeGreaterThan(counts[2])
  expect(counts[2]).toBeGreaterThan(0)
})
