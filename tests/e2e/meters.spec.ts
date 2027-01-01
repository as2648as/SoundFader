/** 核心的訊息可能累積起來，在同一個工作裡連續處理；音量表要等畫面更新完才讀元件的內容。 */
import type { Page } from '@playwright/test'
import { expect, painted, type PanelPage, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

/** 一支推桿的音量表蓋住多少；改變就代表有更新。 */
const covers = (panel: PanelPage, id: string) =>
  panel.channel(id).locator('.cover').evaluateAll((all) => all.map((one) => (one as HTMLElement).style.transform))

/** 全部安靜，等畫面不再改變。 */
async function silence(page: Page) {
  await page.evaluate(() => window.fakeCore.holdLevels({}))
  await expect.poll(() => page.evaluate(() => window.panel.meters.isOverloaded('f1'))).toBe(false)
  await painted(page)
}

test('輸出消失後馬上收到電平_沒有錯誤，其他音量表照常更新', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    // 清單替每個輸出放一條精簡的推桿
    window.useLayout('list')
  })
  await expect(panel.channel('f1')).toBeVisible()
  await silence(page)
  const silent = await covers(panel, 'f1')
  await page.evaluate(() => {
    // 核心在收到新的訂閱以前，送的仍是舊的對照表，所以先留住一筆
    const { meters } = window.panel
    const receive = meters.receive.bind(meters)
    let waiting: ArrayBuffer | undefined
    meters.receive = (frame) => (waiting = frame)
    window.fakeCore.holdLevels({ f1: [-10, -10] })
    window.fakeCore.setWindows(false)
    receive(waiting!, performance.now())
    meters.receive = receive
  })
  await painted(page)
  expect(await covers(panel, 'f1')).not.toEqual(silent)
})

test('隱藏上限最高的輸出_刻度跟著改變，沒有錯誤，音量表照常更新', async ({ panel, page }) => {
  const top = () => page.evaluate(() => window.panel.scale.top)
  const fader = await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).groups.win.faders[0])
  await page.evaluate((id) => window.fakeCore.request('fader.update', { id, maxDb: 24 }), fader)
  await expect.poll(top).toBe(24)
  await silence(page)
  await page.evaluate(() => window.fakeCore.request('group.update', { id: 'win', hidden: true }))
  await expect.poll(top).toBe(12)
  const silent = await covers(panel, 'f1')
  await page.evaluate(() => window.fakeCore.holdLevels({ f1: [-10, -10] }))
  await expect.poll(() => covers(panel, 'f1')).not.toEqual(silent)
})
