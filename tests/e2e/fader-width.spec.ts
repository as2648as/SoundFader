/** 直向推桿的寬度：差一點放得下時縮窄、使用者固定的寬度，以及旋鈕跟著寬度改變大小。 */
import type { Page } from '@playwright/test'
import { arranged, expect, openLayouts, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

/** 清單同時顯示好幾個輸出。 */
const showTogether = (page: Page, open: string[]) =>
  page.evaluate(async (ids) => {
    window.useLayout('list', { direction: 'vertical' })
    window.panel.saveShared('soundfader.layouts/list', { version: 1, open: ids, folded: [] })
  }, open)

/** 每張卡片的上緣與裡面推桿的寬。 */
async function measured(page: Page) {
  await arranged(page)
  return page.locator('main .card').evaluateAll((all) =>
    all.map((card) => {
      const strips = [...card.querySelectorAll<HTMLElement>('[data-strip]')]
      return {
        top: (card as HTMLElement).offsetTop,
        widths: strips.filter((one) => !('master' in one.dataset)).map((one) => Math.round(one.offsetWidth)),
        master: strips.find((one) => 'master' in one.dataset)!.offsetWidth,
        height: (card as HTMLElement).offsetHeight,
      }
    }),
  )
}

const setWidth = (page: Page, width: number | 'auto') =>
  page.evaluate((value) => void window.panel.look.setLayoutOption('verticalWidth', value), width)

test('兩個輸出差一點放得進一列_推桿縮窄並排，固定成通常的寬度就和原本一樣上下放', async ({ page }) => {
  await showTogether(page, ['dac', 'win'])
  const [dac, win] = await measured(page)
  expect(dac.top).toBe(win.top)
  for (const width of [...dac.widths, ...win.widths]) {
    expect(width).toBeGreaterThanOrEqual(60)
    expect(width).toBeLessThan(84)
  }
  await setWidth(page, 84)
  const fixed = await measured(page)
  expect(fixed[0].top).toBeLessThan(fixed[1].top)
  expect(fixed.flatMap(({ widths, master }) => [...widths, master - 16])).toEqual(Array(10).fill(84))
})

test('在排法面板拖動寬度_從目前的寬度開始並馬上改變，勾選自動後恢復', async ({ panel, page }) => {
  await page.evaluate(() => window.useLayout('list', { direction: 'vertical' }))
  const width = () => panel.channel('f1').evaluate((strip) => (strip as HTMLElement).offsetWidth)
  const automatic = await width()
  const popup = await openLayouts(page)
  const slider = popup.getByRole('slider', { name: '推桿寬度' })
  await expect(slider).toHaveValue(String(automatic))
  await slider.fill('140')
  await expect.poll(width).toBe(140)
  await expect.poll(() => panel.channel('dac').evaluate((strip) => (strip as HTMLElement).offsetWidth)).toBe(156)
  await popup.getByRole('group', { name: '推桿寬度' }).getByRole('checkbox', { name: '配合視窗自動調整' }).check()
  await expect.poll(width).toBe(automatic)
  await popup.getByRole('group', { name: '方向' }).getByRole('button', { name: '橫向' }).click()
  await expect(slider).toHaveCount(0)
})

for (const style of ['inside', 'beside', 'meter', 'knob']) {
  test(`${style} 固定成最窄與最寬_名稱、數值與按鈕仍然看得到，不會改用備用的樣式`, async ({ page }) => {
    await page.evaluate((key) => window.useStyle(key), style)
    for (const open of [['dac'], ['dac', 'vmic']]) {
      await showTogether(page, open)
      for (const width of [54, 160]) {
        await setWidth(page, width)
        await arranged(page)
        // 大小不再改變時才會檢查
        await page.waitForTimeout(100)
        expect(await page.evaluate(() => window.panel.failedStyle?.id ?? null), `${open.length} 個輸出，寬 ${width}`).toBeNull()
        await expect(page.locator('main [data-channel=f1]').getByRole('button', { name: '獨奏' })).toBeInViewport()
      }
    }
  })
}

test.describe('旋鈕', () => {
  const dial = (page: Page, id: string) => page.locator(`[data-channel=${id}] .dial`).evaluate((one) => (one as HTMLElement).offsetWidth)

  test('寬度改變_旋鈕與高度跟著改變，通常的寬度和原本一樣大，卡片沒有多餘的空白', async ({ page }) => {
    await page.evaluate(() => window.useStyle('knob'))
    await showTogether(page, ['dac', 'vmic'])
    const heights: number[] = []
    const spaces: number[][] = []
    for (const [width, size] of [[58, 43], [84, 66], [108, 80], [160, 132]]) {
      await setWidth(page, width)
      const [card] = await measured(page)
      expect(card.widths[0]).toBe(width)
      expect(await dial(page, 'f1'), `寬 ${width}`).toBe(size)
      spaces.push(await page.locator('main .card').first().evaluate((one) => {
        const title = one.firstElementChild!.getBoundingClientRect()
        const strip = one.querySelector('[data-strip]')!.getBoundingClientRect()
        return [strip.top - title.bottom, one.getBoundingClientRect().bottom - strip.bottom].map(Math.round)
      }))
      heights.push(card.height)
    }
    // 推桿的上下只有固定的間距，不因為旋鈕變小多出空白
    expect(spaces).toEqual(Array(4).fill(spaces[2]))
    expect(heights[0]).toBeLessThan(heights[1])
    expect(heights[1]).toBeLessThan(heights[2])
    expect(heights[2]).toBeLessThan(heights[3])
  })

  test('群組比需要的窄一點_旋鈕的外圈不會讓群組可以左右捲動', async ({ page }) => {
    await page.evaluate(() => window.useStyle('knob'))
    await page.evaluate(() => window.useLayout('flow', { direction: 'vertical', columns: '2' }))
    for (let width = 760; width <= 1180; width += 30) {
      await page.setViewportSize({ width, height: 800 })
      await arranged(page)
      const extra = await page.locator('main .group').evaluateAll((all) =>
        all.map((one) => {
          // 推桿縮到最窄仍放不下時，才需要捲動
          const strips = [...one.querySelectorAll<HTMLElement>('[data-strip]')]
          const inside = strips.every((strip) => strip.getBoundingClientRect().right <= one.getBoundingClientRect().left + one.clientWidth + 1)
          return inside ? one.scrollWidth - one.clientWidth : 0
        }),
      )
      expect(Math.max(...extra), `視窗寬 ${width}`).toBe(0)
    }
  })

  test('高度固定的樣式_排法頁仍然可以調推桿寬度', async ({ page }) => {
    await page.evaluate(() => window.useStyle('knob'))
    const popup = await openLayouts(page)
    await expect(popup.getByRole('slider', { name: '推桿寬度' })).toHaveCount(1)
    await expect(popup.getByRole('slider', { name: '推桿高度' })).toHaveCount(0)
  })
})
