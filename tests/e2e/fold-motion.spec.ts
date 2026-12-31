/** 收合與展開的動畫：推桿那一層不可暫時變成可以捲動，否則會冒出捲軸把推桿壓矮。 */
import type { Page } from '@playwright/test'
import { arranged, card, chooseLayout, expect, findProblems, overview, places, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

/**
 * 點標題後，把動畫停在固定的幾個時間各量一次，不受電腦快慢影響。
 * 測試的瀏覽器不畫捲軸，所以改看能不能橫向捲動。
 */
const watchToggle = (page: Page, id: string) =>
  page.evaluate(async (group) => {
    const strips = () =>
      Object.fromEntries(
        [...document.querySelectorAll<HTMLElement>('.view [data-strip]')].map((one) => {
          const slider = one.querySelector<HTMLElement>('[role=slider]')!
          return [one.dataset.channel!, `${one.offsetLeft} ${one.offsetWidth} ${slider.offsetHeight}`]
        }),
      )
    const frame = () => new Promise((done) => requestAnimationFrame(done))
    document.querySelector<HTMLElement>(`[data-group=${group}] h3`)!.click()
    const scrolling = new Set<string>()
    const seen: Record<string, string>[] = []
    const animations = () =>
      [...document.querySelectorAll('.card')]
        .flatMap((one) => one.getAnimations({ subtree: true }))
        .filter(({ effect, playState }) => playState !== 'finished' && effect!.getComputedTiming().endTime !== Infinity)
    const STOPS = 12
    let moved = 0
    // 點擊後馬上就有動畫；不等下一格，才能在播放前停住
    await new Promise((done) => setTimeout(done))
    for (let stop = 0; stop < STOPS; stop++) {
      for (const one of animations()) {
        one.pause()
        one.currentTime = (Number(one.effect!.getComputedTiming().endTime) * stop) / STOPS
      }
      await frame()
      if (animations().length > 0) moved++
      seen.push(strips())
      for (const one of document.querySelectorAll<HTMLElement>('.card .group')) {
        if (one.scrollWidth > one.clientWidth && ['auto', 'scroll'].includes(getComputedStyle(one).overflowX)) scrolling.add(one.closest<HTMLElement>('.card')!.ariaLabel!)
      }
    }
    for (const one of animations()) one.finish()
    await frame()
    const final = strips()
    const changed = seen.flatMap((sizes) => Object.keys(final).filter((channel) => sizes[channel] !== final[channel]))
    return { moved: moved === STOPS, scrolling: [...scrolling], changed: [...new Set(changed)] }
  }, id)

for (const [name, layout] of [['依序排列', 'flow'], ['自由擺放', 'grid']] as const) {
  test(`${name} 直向收合與展開_動畫期間不能橫向捲動，推桿在群組裡的位置與寬高不變`, async ({ page }) => {
    // 兩種寬度的群組會跨過樣式依寬度改變間距的地方
    for (const width of [1180, 1464]) {
      await page.setViewportSize({ width, height: 975 })
      await overview(page, 'vertical')
      await chooseLayout(page, layout)
      await arranged(page)
      for (const id of ['dac', 'win', 'dac', 'win']) {
        expect(await watchToggle(page, id), `${width} ${id}`).toEqual({ moved: true, scrolling: [], changed: [] })
      }
    }
  })
}

test('推桿縮到最窄仍放不下_展開的動畫中與結束後都可以橫向捲動', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 })
  await page.evaluate(async () => {
    window.fakeCore.addSurround()
    for (const { id, plugin } of window.panel.snapshot.sources) {
      if (plugin === 'matrix') await window.fakeCore.request('fader.add', { group: 'dac', source: id }).catch(() => {})
    }
  })
  await overview(page, 'vertical')
  await card(page, 'dac').getByRole('heading').click()
  await arranged(page)
  const faders = card(page, 'dac').locator('.group')
  const canScroll = () => faders.evaluate((one) => (one.scrollTo(30, 0), one.scrollLeft))
  expect(await canScroll()).toBe(0)
  await card(page, 'dac').getByRole('heading').click()
  await expect(card(page, 'dac').locator('[data-channel=f1]')).toBeVisible()
  expect(await canScroll()).toBe(30)
  await arranged(page)
  expect(await canScroll()).toBe(30)
})

test('動畫中再次點擊、改視窗大小、換方向與換排法_停下後的位置和沒有動畫時相同', async ({ page }) => {
  await overview(page, 'vertical')
  const toggle = (id: string) => card(page, id).getByRole('heading').evaluate((one: HTMLElement) => one.click())
  const steps: [string, () => Promise<unknown>][] = [
    ['連點兩次', async () => (await toggle('win'), await toggle('win'))],
    ['連點不同的群組', async () => (await toggle('dac'), await toggle('win'))],
    ['改視窗大小', async () => (await toggle('phone'), await page.setViewportSize({ width: 900, height: 700 }))],
    ['換方向', async () => (await toggle('phone'), await overview(page, 'horizontal'))],
    ['換排法', async () => (await toggle('vmic'), await chooseLayout(page, 'grid'), await chooseLayout(page, 'flow'))],
  ]
  await chooseLayout(page, 'flow')
  await arranged(page)
  for (const [name, run] of steps) {
    await run()
    const after = await places(page)
    expect(await findProblems(page), name).toEqual([])
    // 重新量一次；沒有動畫
    await page.evaluate(() => window.panel.updateSettings({ soloButton: false }))
    await page.evaluate(() => window.panel.updateSettings({ soloButton: true }))
    expect(await places(page), name).toEqual(after)
  }
})

test('減少動態效果_收合後直接到定位', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await overview(page, 'vertical')
  await chooseLayout(page, 'flow')
  await arranged(page)
  expect(await watchToggle(page, 'dac')).toEqual({ moved: false, scrolling: [], changed: [] })
})
