/** 折疊群組和多聲道、可用上限、插件摘要同時出現的情況。 */
import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

const HOT = 'rgb(255, 93, 119)'

const arrow = (page: Page, id: string) => page.locator(`[data-group=${id}] [aria-expanded]`)

const painted = (page: Page) =>
  page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))))

/** 記下之後送到核心的音量，用來確認沒有多餘的寫入。 */
const recordWrites = (page: Page) =>
  page.evaluateHandle(() => {
    const written: unknown[] = []
    const { fakeCore } = window
    const request = fakeCore.request.bind(fakeCore)
    fakeCore.request = (method, params) => {
      if (method === 'fader.set' && 'db' in params) written.push(params.db)
      return request(method, params)
    }
    return written
  })

test.use({ viewport: { width: 1180, height: 800 } })

test.beforeEach(({ page }) => page.evaluate(() => window.panel.updateSettings({ view: 'overview' })))

test.describe('折疊的多聲道群組', () => {
  test.beforeEach(({ page }) =>
    page.evaluate(() => {
      window.fakeCore.addSurround()
      window.fakeCore.holdLevels({})
      window.panel.setFolded(['theater', 'recorder'], true)
    }),
  )

  test('第三聲道以後過載_總輸出與裡面的推桿都會讓箭頭變紅', async ({ page }) => {
    await expect(arrow(page, 'theater')).not.toHaveCSS('color', HOT)
    const quiet = Array(8).fill(-30)
    await page.evaluate((levels) => window.fakeCore.holdLevels({ theater: levels }), quiet.with(6, 1))
    await expect(arrow(page, 'theater')).toHaveCSS('color', HOT)
    await expect(arrow(page, 'recorder')).not.toHaveCSS('color', HOT)
    await page.evaluate((levels) => window.fakeCore.holdLevels({ s5: [-30, -30], s6: [-30, -30], s4: levels }), quiet.with(7, 1))
    await expect(arrow(page, 'theater')).toHaveCSS('color', HOT)
  })

  test('總輸出合併成一條時_高度是全部聲道中最大的', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.holdLevels({ theater: [-60, -60, -60, -60, -60, 0, -60, -60] }))
    const cover = panel.channel('theater').locator('.bar .cover')
    await expect(cover).toHaveCount(1)
    // 0 dB 在行程的四分之三
    await expect.poll(() => cover.evaluate((element) => new DOMMatrix(getComputedStyle(element).transform).a)).toBeCloseTo(0.25, 2)
  })

  test('各聲道分開_放得下就分開，放不下自動合併，都不超出音量表', async ({ panel, page }) => {
    for (const faderStyle of ['split', 'meterInside', 'meterFirst'] as const) {
      await page.evaluate((style) => window.panel.updateSettings({ meterChannels: 'split', faderStyle: style }), faderStyle)
      // 環繞喇叭用到 8 個聲道，錄音用到 4 個
      await expect(panel.channel('theater').locator('.bar')).toHaveCount(1)
      await expect(panel.channel('recorder').locator('.bar')).toHaveCount(4)
      for (const width of [400, 620, 1180]) {
        await page.setViewportSize({ width, height: 800 })
        await painted(page)
        const problems = await page.locator('[data-folded] .meter').evaluateAll((meters) =>
          meters.flatMap((meter) => {
            const outer = meter.getBoundingClientRect()
            let last = outer.top
            return [...meter.children].flatMap((bar) => {
              const { top, bottom, height } = bar.getBoundingClientRect()
              const isWrong = top < last - 0.01 || bottom > outer.bottom + 0.01 || height < 2
              last = bottom
              return isWrong ? [`${top} ${bottom} ${outer.top} ${outer.bottom}`] : []
            })
          }),
        )
        expect(problems, `${faderStyle} ${width}`).toEqual([])
      }
    }
  })
})

test('折疊的總輸出_超過上限的行程變淡，提示顯示軟體自己的百分比', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.setFolded(['ws', 'dac'], true)
  })
  await expect(panel.channel('dac').locator('.beyond')).toHaveCount(0)
  const box = (part: string) => panel.channel('ws').locator(part).evaluate((element) => {
    const { left, right, top, bottom } = element.getBoundingClientRect()
    return { left, right, top, bottom }
  })
  const [beyond, zero, well] = [await box('.beyond'), await box('.zero'), await box('.well')]
  expect(Math.abs(beyond.left - zero.left)).toBeLessThanOrEqual(1)
  // 外框的邊線是 1px
  expect(Math.abs(beyond.right - well.right)).toBeLessThanOrEqual(1.5)
  expect(beyond.top).toBeGreaterThanOrEqual(well.top)
  expect(beyond.bottom).toBeLessThanOrEqual(well.bottom)
  await expect(panel.level('ws')).toHaveAttribute('title', /^Windows 音量 \d+%\n/)
})

test('上限是 0 dB 的推桿_往上滾到 0 dB 後不再寫入，往下馬上有反應', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.setFolded(['ws'], true)
    window.panel.setLevel('ws', -1)
  })
  await expect.poll(() => panel.coreLevel('ws')).toBe(-1)
  await page.clock.install()
  await page.clock.pauseAt(Date.now() + 1000)
  const written = await recordWrites(page)
  await panel.slider('ws').hover()
  // 停頓超過 300 ms 後再往上，也不能再寫入
  for (const wait of [50, 50, 400, 400, 50]) {
    await page.mouse.wheel(0, -100)
    await page.clock.runFor(wait)
    await expect(panel.level('ws')).toHaveValue('0.0')
  }
  expect(await written.jsonValue()).toEqual([0])
  await page.mouse.wheel(0, 100)
  await page.clock.runFor(50)
  await expect(panel.level('ws')).toHaveValue('-1.0')
  expect(await written.jsonValue()).toEqual([0, -1])
})

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  test(`群組標題 ${language}_摘要、箭頭、虛擬音效與標籤同時出現仍是一行，不重疊`, async ({ page }) => {
    await page.evaluate((to) => {
      window.fakeCore.setWindows(true)
      window.fakeCore.addWindowsSummary('192 kHz · 21.3 ms')
      window.panel.updateSettings({ language: to, summaries: { matrix: 'group', windows: 'group' } })
      window.panel.chooseMenuItem('ws', 'option\nwindows/communications\nws')
      window.panel.setSolo('w1', true)
      window.panel.setSolo('f1', true)
    }, language)
    await expect(page.locator('[data-group=ws] .group-title small')).toHaveText('192 kHz · 21.3 ms')
    for (const folded of [false, true]) {
      await page.evaluate((on) => window.panel.setFolded(window.panel.groups.map(({ id }) => id), on), folded)
      for (const [width, columns] of [[400, null], [400, 4], [500, 4], [560, 4], [620, null], [620, 4], [900, 4], [1180, 4], [1180, 3], [1600, 4]] as const) {
        await page.setViewportSize({ width, height: 522 })
        await page.evaluate((count) => window.panel.updateSettings({ columns: count }), columns)
        await painted(page)
        const problems = await page.locator('.group-title').evaluateAll((titles) =>
          titles.flatMap((title) => {
            const card = title.closest('.card')!.getBoundingClientRect()
            const row = title.getBoundingClientRect()
            const visible = (selector: string) =>
              [...title.querySelectorAll(selector)]
                .map((element) => ({ name: selector, box: element.getBoundingClientRect() }))
                .filter(({ box }) => box.width > 0)
            const parts = ['.arrow[aria-expanded]', 'h3 > span', 'h3 > small', ':scope > b', '.badge', '.options button'].flatMap(visible)
            const found = parts.flatMap(({ name, box }) => {
              if (box.top < row.top - 1 || box.bottom > row.bottom + 1) return [`${name} 超出這一行`]
              return box.left < card.left || box.right > card.right + 1 ? [`${name} 超出群組`] : []
            })
            parts.sort((a, b) => a.box.left - b.box.left)
            for (const [index, part] of parts.entries()) {
              const next = parts[index + 1]
              if (next && part.box.right > next.box.left + 1) found.push(`${part.name} 蓋到 ${next.name}`)
            }
            const name = title.querySelector('h3 > span')!
            if (name.clientWidth < 12) found.push(`名稱只剩 ${name.clientWidth}px`)
            return found.map((problem) => `${Math.round(card.width)}：${problem}`)
          }),
        )
        expect(problems, `${width} 每列 ${columns} 折疊 ${folded}`).toEqual([])
      }
    }
  })
}
