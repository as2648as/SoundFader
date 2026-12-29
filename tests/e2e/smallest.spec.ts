/** 視窗縮到最矮時：狀態列完整、內容都捲得到、浮動視窗不超出。 */
import type { Page } from '@playwright/test'
import { arranged, chooseLayout, expect, test } from './fixtures.ts'

test.use({ contextOptions: { reducedMotion: 'reduce' } })

const SIZES = [[620, 428], [400, 428]] as const
const DIRECTIONS = ['vertical', 'horizontal'] as const
/** 推桿再矮就不好拖曳，改為捲動。 */
const SHORTEST_FADER = 56

/** 按鈕區改成幾列；0 是沒有按鈕，也就沒有按鈕區。 */
const setPadRows = (page: Page, rows: number) =>
  page.evaluate(async (count) => {
    const { pads } = await window.fakeCore.request('state.get', {})
    if (count === 0) for (const id of Object.keys(pads)) await window.fakeCore.request('pad.remove', { id })
    else await window.fakeCore.request('pad.place', { pads: [{ id: 'restart', x: 4, y: count - 1, w: 2, h: 1 }] })
  }, rows)

/** 找出捲動後仍被切掉或蓋住的項目，以及沒有完整顯示的狀態列。 */
async function findUnreachable(page: Page, selector: string) {
  // 設定頁沒有推桿區
  if ((await page.locator('.view').count()) > 0) await arranged(page)
  return page.evaluate((wanted) => {
    const footer = document.querySelector('footer')!.getBoundingClientRect()
    const problems = footer.bottom > innerHeight || footer.height < 43 ? ['狀態列不完整'] : []
    if (document.scrollingElement!.scrollHeight > innerHeight) problems.push('整個頁面可以捲動')
    const elements = [...document.querySelectorAll<HTMLElement>(wanted)].filter((element) => element.offsetWidth > 0)
    if (elements.length === 0) problems.push('沒有要檢查的項目')
    for (const element of elements) {
      element.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      const box = element.getBoundingClientRect()
      const name = `${element.className} ${element.getAttribute('aria-label') ?? element.textContent!.trim()}`
      const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
      if (!hit || !element.contains(hit)) problems.push(`按不到：${name}`)
      for (let outer = element.parentElement; outer; outer = outer.parentElement) {
        if (getComputedStyle(outer).overflowY === 'visible') continue
        const limit = outer.getBoundingClientRect()
        if (box.top < limit.top - 1 || box.bottom > limit.bottom + 1) problems.push(`被切掉：${name}`)
      }
    }
    return problems
  }, selector)
}

/** 找出太矮的推桿，以及同一支推桿裡互相重疊的部分。 */
const findSqueezed = (page: Page) =>
  page.evaluate((shortest) => {
    const problems: string[] = []
    for (const strip of document.querySelectorAll('.view [data-strip]')) {
      const name = strip.getAttribute('aria-label')
      if (strip.querySelector('[role=slider]')!.getBoundingClientRect().height < shortest) problems.push(`${name} 太矮`)
      const parts = ['.title', '.level', '.fader', '.buttons'].map((part) => strip.querySelector(part)!.getBoundingClientRect())
      const ends = [...parts.slice(1).map(({ top }) => top), strip.getBoundingClientRect().bottom]
      parts.forEach((part, index) => part.bottom > ends[index] + 1 && problems.push(`${name} 第 ${index + 1} 部分重疊`))
    }
    return problems
  }, SHORTEST_FADER)

const CONTENT = '.view [role=slider], .view [data-channel] button, .area > button, .area [data-pad]'

for (const [width, height] of SIZES) {
  test.describe(`${width} × ${height}`, () => {
    test.use({ viewport: { width, height } })

    for (const rows of [0, 1, 4]) {
      test(`按鈕 ${rows} 列_每種畫面的狀態列都完整，推桿與按鈕都捲得到且不重疊`, async ({ page }) => {
        await setPadRows(page, rows)
        for (const direction of DIRECTIONS) {
          for (const layout of [null, 'fill', 'pack', 'side', 'rail', 'grid'] as const) {
            await page.evaluate(
              ([view, to]) => window.panel.updateSettings({ view, directions: { [view]: to } }),
              [layout ? 'overview' : 'single', direction] as const,
            )
            if (layout) await chooseLayout(page, layout)
            const where = `${layout ?? '單一輸出'} ${direction}`
            expect(await findUnreachable(page, CONTENT), where).toEqual([])
            expect(await findSqueezed(page), where).toEqual([])
          }
        }
      })
    }

    test('編輯版面_推桿、按鈕與側欄都捲得到', async ({ page }) => {
      for (const view of ['single', 'overview'] as const) {
        for (const direction of DIRECTIONS) {
          await page.evaluate(
            ([to, d]) => {
              window.panel.updateSettings({ view: to, directions: { [to]: d } })
              window.panel.editor.enter()
              window.panel.editor.select(null)
            },
            [view, direction] as const,
          )
          expect(await findUnreachable(page, CONTENT), `${view} ${direction}`).toEqual([])
          expect(await findSqueezed(page), `${view} ${direction}`).toEqual([])
          for (const selection of [{ kind: 'channel', id: 'f2' }, { kind: 'pad', id: 'listen' }, { kind: 'newFader' }] as const) {
            await page.evaluate((to) => window.panel.editor.select(to), selection)
            const where = `${view} ${direction} ${selection.kind}`
            expect(await findUnreachable(page, 'aside button, aside input, aside select'), where).toEqual([])
          }
        }
      }
    })

    test('總覽直向填滿空間_第一組推桿連同靜音按鈕不用捲動就看得完整', async ({ page }) => {
      await page.evaluate(() => window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } }))
      await arranged(page)
      const view = (await page.locator('.view').boundingBox())!
      const card = (await page.locator('.card').first().boundingBox())!
      expect(card.y + card.height).toBeLessThanOrEqual(view.y + view.height)
    })

    test('設定的每一頁_捲得到最後一個項目', async ({ page }) => {
      await page.evaluate(() => window.fakeCore.setWindows(true))
      await page.getByRole('button', { name: '設定', exact: true }).click()
      const pages = await page.locator('[data-page]').evaluateAll((tabs) => tabs.map((tab) => (tab as HTMLElement).dataset.page!))
      expect(pages.length).toBeGreaterThan(9)
      for (const name of pages) {
        await page.locator(`[data-page="${name}"]`).click()
        expect(await findUnreachable(page, `[data-page="${name}"]`), name).toEqual([])
        const problems = await page.evaluate(() => {
          const pane = document.querySelector<HTMLElement>('[role=tabpanel]')!
          pane.scrollTop = pane.scrollHeight
          const last = pane.querySelector('.content')!.getBoundingClientRect()
          const footer = document.querySelector('footer')!.getBoundingClientRect()
          return pane.clientHeight < 200 || last.bottom > footer.top ? ['看不到最後面'] : []
        })
        expect(problems, name).toEqual([])
      }
    })

    test.describe('浮動視窗', () => {
      /** 完整留在視窗內，裡面的項目也都捲得到。 */
      async function expectFits(page: Page, items: string) {
        const popup = page.locator('[data-popup]')
        await expect(popup).toBeInViewport({ ratio: 1 })
        expect(await findUnreachable(page, items)).toEqual([])
      }

      test('推桿的右鍵選單_在最下面開啟也完整', async ({ panel, page }) => {
        await page.evaluate(() => {
          window.fakeCore.addManyOutputs()
          window.panel.updateSettings({ view: 'overview' })
        })
        await arranged(page)
        await page.locator('[data-group=ws] h3').scrollIntoViewIfNeeded()
        await page.locator('[data-group=ws] h3').click({ button: 'right' })
        await expectFits(page, '[data-popup] button')
        await page.keyboard.press('Escape')
        await panel.channel('w1').locator('.title').last().click()
        await expectFits(page, '[data-popup] button')
      })

      test('總覽排法、輸出位置、展開的輸出清單與訊息_都完整', async ({ page }) => {
        await page.evaluate(() => {
          window.fakeCore.addManyOutputs()
          window.panel.selectGroup('dac')
        })
        await page.locator('[data-opens=outputs]').click()
        await expectFits(page, '[data-popup] [role=tab]')
        await page.keyboard.press('Escape')
        await page.locator('[data-opens=position]').click()
        await expectFits(page, '[data-popup] button')
        await page.evaluate(() => window.panel.updateSettings({ view: 'overview' }))
        await chooseLayout(page, 'pack')
        await page.locator('[data-opens=layout]').click()
        await expectFits(page, '[data-popup] button, [data-popup] input')
        await page.evaluate(() => {
          for (let i = 0; i < 6; i++) window.fakeCore.setPluginState('matrix', i % 2 ? 'connected' : 'failed')
          window.fakeCore.offerUpdate('9.9.9', '- 新功能\n'.repeat(30))
        })
        await page.locator('[data-opens=messages]').click()
        await expectFits(page, '[data-popup] button')
      })

      for (const rows of [1, 4]) {
        test(`按鈕 ${rows} 列_多選項的選單完整，一次至少看得到兩個選項`, async ({ page }) => {
          await setPadRows(page, rows)
          // 按鈕可能捲到內容區的最上面或最下面
          for (const block of ['start', 'end'] as const) {
            const pad = page.locator('[data-pad=listen]')
            await pad.evaluate((element, to) => element.scrollIntoView({ block: to }), block)
            await pad.evaluate((element) => (element as HTMLElement).click())
            await expectFits(page, '[data-popup] button')
            const menu = (await page.locator('[data-popup]').boundingBox())!
            const box = (await pad.boundingBox())!
            expect(menu.height, block).toBeGreaterThanOrEqual(68)
            expect(menu.y >= box.y + box.height || menu.y + menu.height <= box.y, '沒有蓋住按鈕').toBe(true)
            await page.keyboard.press('Escape')
          }
        })
      }

      test('內容很多的提示_留在標題列與狀態列之間，最後的按鈕捲得到', async ({ page }) => {
        await page.evaluate(() => {
          window.panel.updateSettings({ language: 'en' })
          window.fakeCore.propose(10)
        })
        await page.getByRole('button', { name: 'Show all 20' }).click()
        await expectFits(page, '[data-popup] button')
        const toast = (await page.locator('[data-popup]').boundingBox())!
        const [header, footer] = [(await page.locator('.app > header').boundingBox())!, (await page.locator('footer').boundingBox())!]
        expect(toast.y).toBeGreaterThanOrEqual(header.y + header.height)
        expect(toast.y + toast.height).toBeLessThanOrEqual(footer.y)
      })
    })
  })
}
