import type { Page } from '@playwright/test'
import { expect, recordRequests, test } from './fixtures.ts'

const scrollTop = (page: Page) => page.locator('.view').evaluate((view) => view.scrollTop)

/** 時間由測試推進，不受電腦快慢影響。 */
const stopTime = async (page: Page) => {
  await page.clock.install()
  await page.clock.pauseAt(Date.now() + 1000)
}

test.describe('總覽可以捲動時', () => {
  test.use({ viewport: { width: 900, height: 520 } })

  test.beforeEach(async ({ page }) => {
    await page.evaluate(() => window.useView('overview'))
    await expect(page.getByRole('heading', { name: 'Topping DAC' })).toBeVisible()
    await stopTime(page)
  })

  test('捲動途中經過推桿_繼續捲動，停 250 ms 後才調整音量', async ({ panel, page }) => {
    await page.getByRole('heading', { name: 'Topping DAC' }).hover()
    await page.mouse.wheel(0, 40)
    await expect.poll(() => scrollTop(page)).toBe(40)

    await panel.slider('f3').hover()
    for (const top of [60, 80]) {
      await page.clock.runFor(200)
      await page.mouse.wheel(0, 20)
      await expect.poll(() => scrollTop(page)).toBe(top)
    }
    expect(await panel.coreLevel('f3')).toBe(0)

    // 瀏覽器把短時間內、滑鼠沒有移動的滾動當成同一次捲動，移動後才會重新判斷
    const { x, y } = (await panel.slider('f3').boundingBox())!
    await page.mouse.move(x + 20, y + 16)
    await page.clock.runFor(250)
    await page.mouse.wheel(0, 20)
    await expect(panel.level('f3')).toHaveValue('-0.2')
    expect(await scrollTop(page)).toBe(80)
  })

  test('捲動後推桿剛好移到滑鼠下_不調整音量', async ({ panel, page }) => {
    // 標題捲動 40px 後，同一個位置是第一支推桿
    await page.getByRole('heading', { name: 'Topping DAC' }).hover()
    await page.mouse.wheel(0, 40)
    await expect.poll(() => scrollTop(page)).toBe(40)
    expect(await panel.coreLevel('f1')).toBe(-12)
    await expect(panel.level('f1')).toHaveValue('-12.0')
  })

  test('在推桿外框旁邊滾動_捲動畫面而不調整音量', async ({ panel, page }) => {
    const row = (await panel.channel('f3').boundingBox())!
    const well = (await panel.slider('f3').boundingBox())!
    await page.mouse.move(well.x + well.width / 2, (row.y + well.y) / 2)
    await page.mouse.wheel(0, 40)
    await expect.poll(() => scrollTop(page)).toBe(40)
    expect(await panel.coreLevel('f3')).toBe(0)
  })
})

test('畫面不能捲動_從旁邊移到推桿可以立刻調整音量', async ({ panel, page }) => {
  await page.setViewportSize({ width: 900, height: 700 })
  await stopTime(page)
  const strip = (await panel.channel('f1').boundingBox())!
  await page.mouse.move(strip.x + 4, strip.y + 4)
  await page.mouse.wheel(0, 100)
  await panel.slider('f1').hover()
  await page.mouse.wheel(0, 100)
  await expect(panel.level('f1')).toHaveValue('-13.0')
})

test('連續往上滾到 0 dB_先停住，休息後才超過', async ({ panel, page }) => {
  await stopTime(page)
  await page.evaluate(() => window.panel.setLevel('f3', -1))
  await page.clock.runFor(50)
  await panel.slider('f3').hover()
  const up = async (level: string) => {
    await page.mouse.wheel(0, -100)
    await expect(panel.level('f3')).toHaveValue(level)
  }
  await up('0.0')
  await page.clock.runFor(100)
  await up('0.0')
  await page.clock.runFor(300)
  await up('+1.0')
})

test('觸控板慢慢滑_依總量調整，還沒累積到 0.1 dB 時不送出', async ({ panel, page }) => {
  await stopTime(page)
  const sent = await recordRequests(page)
  await panel.slider('f3').hover()
  const slide = async (delta: number) => {
    await page.mouse.wheel(0, delta)
    await page.clock.runFor(400)
  }
  for (let count = 0; count < 20; count++) await slide(-4)
  await expect(panel.level('f3')).toHaveValue('+0.8')
  await slide(4)
  await slide(4)
  await expect(panel.level('f3')).toHaveValue('+0.8')
  await slide(4)
  await expect(panel.level('f3')).toHaveValue('+0.7')
  const levels = (await sent.jsonValue()).filter(({ method }) => method === 'fader.set').map(({ params }) => (params as { db: number }).db)
  expect(levels).toEqual([0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.7])
})

test('一次滾動超過一格_只調整一格', async ({ panel, page }) => {
  await panel.slider('f1').hover()
  await page.mouse.wheel(0, 350)
  await expect(panel.level('f1')).toHaveValue('-13.0')
})

test('滾動量以行計算_一個事件是一格', async ({ panel }) => {
  await panel.slider('f1').dispatchEvent('wheel', { deltaY: 3, deltaMode: 1 })
  await expect(panel.level('f1')).toHaveValue('-13.0')
})
