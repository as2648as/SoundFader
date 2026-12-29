/** 排法在空著的地方加上說明：文字由主程式畫。 */
import type { Page } from '@playwright/test'
import type { Result } from '../../ui/layout-plugins/api.ts'
import { openWithHooks } from './fake-layouts.ts'
import { arranged, expect, findProblems, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

/** 在群組右邊放一塊窄的說明。 */
function finish({ height, boxes }: Result): Result {
  const x = Math.max(...Object.values(boxes).map(({ width }) => width)) + 10
  const text = { en: 'Click a group on the left to open it here', 'zh-TW': '點左側的群組，展開到這裡' }
  return { height, boxes, note: { text, x, y: 40, width: 120, height: 200 } }
}

const note = (page: Page) => page.getByRole('paragraph').filter({ hasText: /展開到這裡|open it here/ })

/** 文字有幾行，以及文字的中央離區域的中央多遠。 */
const measure = (page: Page) =>
  note(page).evaluate((element) => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const [text, area] = [range.getBoundingClientRect(), element.getBoundingClientRect()]
    return {
      lines: new Set([...range.getClientRects()].filter(({ width }) => width > 0).map(({ top }) => Math.round(top))).size,
      off: Math.max(Math.abs(text.left + text.right - area.left - area.right), Math.abs(text.top + text.bottom - area.top - area.bottom)) / 2,
      inside: text.left >= area.left && text.right <= area.right && text.top >= area.top && text.bottom <= area.bottom,
    }
  })

test('說明_依語言顯示在區域中央並換行，換成沒有說明的排法後消失', async ({ page }) => {
  await openWithHooks(page, 'horizontal', `{ finish: ${finish} }`)
  await expect(note(page)).toHaveText('點左側的群組，展開到這裡')
  expect(await findProblems(page)).toEqual([])
  for (const language of ['zh-TW', 'ja'] as const) {
    await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
    await arranged(page)
    const { lines, off, inside } = await measure(page)
    expect(lines, language).toBeGreaterThan(1)
    expect(off, language).toBeLessThan(2)
    expect(inside, language).toBe(true)
  }
  // 沒有寫的語言改用英文
  await expect(note(page)).toHaveText('Click a group on the left to open it here')
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/fill' }))
  await expect(note(page)).toHaveCount(0)
})

test('說明_不攔截滑鼠，也不能成為焦點', async ({ page }) => {
  await openWithHooks(page, 'horizontal', `{ finish: ${finish} }`)
  const reached = await note(page).evaluate((element) => {
    const { left, top, width, height } = element.getBoundingClientRect()
    element.focus()
    return [document.elementFromPoint(left + width / 2, top + height / 2) === element, document.activeElement === element]
  })
  expect(reached).toEqual([false, false])
})
