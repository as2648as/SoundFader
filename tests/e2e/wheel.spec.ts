import type { Page } from '@playwright/test'
import { expect, recordRequests, test } from './fixtures.ts'

const scrollTop = (page: Page) => page.locator('.view').evaluate((view) => view.scrollTop)

const levels = (page: Page) =>
  page.evaluate(async () => Object.values((await window.fakeCore.request('state.get', {})).faders).map(({ id, db }) => [id, db]))

/** 這個位置現在是不是推桿。 */
const isOverSlider = (page: Page, at: { x: number; y: number }) =>
  page.evaluate(({ x, y }) => document.elementFromPoint(x, y)!.closest('[role=slider]') !== null, at)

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

  test('捲動途中推桿滑到滑鼠下_每次滾動只會捲動或調整音量，不會兩個一起發生', async ({ panel, page }) => {
    const title = (await page.getByRole('heading', { name: 'Topping DAC' }).boundingBox())!
    const mouse = { x: title.x + title.width / 2, y: title.y + title.height / 2 }
    await page.mouse.move(mouse.x, mouse.y)
    const read = async () => {
      // 時間停住時，音量要推進時間才會送到核心
      await page.clock.runFor(20)
      return { top: await scrollTop(page), db: (await panel.coreLevel('f1')) as number }
    }
    const results = []
    let before = await read()
    for (let count = 0; count < 6; count++) {
      await page.mouse.wheel(0, 20)
      await expect.poll(read).not.toEqual(before)
      // 先發生的看到了，再等一下，另一個如果也發生才看得到
      await page.clock.runFor(50)
      await new Promise((done) => setTimeout(done, 100))
      const after = await read()
      results.push([after.top > before.top && '捲動', after.db < before.db && '調整'].filter(Boolean).join('又'))
      before = after
    }
    expect(await isOverSlider(page, mouse)).toBe(true)
    expect(results).toEqual(['捲動', '捲動', '調整', '調整', '調整', '調整'])
  })

  test('捲動後把滑鼠移到推桿_不必等待就能調整音量，畫面不再捲動', async ({ panel, page }) => {
    await page.getByRole('heading', { name: 'Topping DAC' }).hover()
    await page.mouse.wheel(0, 40)
    await expect.poll(() => scrollTop(page)).toBe(40)
    await panel.slider('f3').hover()
    await page.mouse.wheel(0, 100)
    await expect(panel.level('f3')).toHaveValue('-1.0')
    expect(await scrollTop(page)).toBe(40)
  })

  test('指著空白處_捲動畫面而不調整音量', async ({ page }) => {
    const before = await levels(page)
    const view = (await page.locator('.view').boundingBox())!
    const at = { x: view.x + 2, y: view.y + 100 }
    await page.mouse.move(at.x, at.y)
    expect(await isOverSlider(page, at)).toBe(false)
    await page.mouse.wheel(0, 40)
    await expect.poll(() => scrollTop(page)).toBe(40)
    expect(await levels(page)).toEqual(before)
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

test('瀏覽器已經開始捲動的事件_取消不了，就不調整音量', async ({ panel }) => {
  const sendWheel = (cancelable: boolean) => panel.slider('f1').dispatchEvent('wheel', { deltaY: 100, cancelable })
  await sendWheel(false)
  await expect(panel.level('f1')).toHaveValue('-12.0')
  await sendWheel(true)
  await expect(panel.level('f1')).toHaveValue('-13.0')
})
