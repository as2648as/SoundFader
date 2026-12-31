/** 側欄與自訂按鈕區可以拖曳調整大小，和清單用同一種邊線。 */
import type { Locator, Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

const LABELS = {
  'zh-TW': ['拖曳調整側欄寬度，雙擊還原', '拖曳調整按鈕高度，雙擊還原'],
  'zh-CN': ['拖动调整侧栏宽度，双击还原', '拖动调整按钮高度，双击还原'],
  ja: ['ドラッグでサイドバーの幅を変更、ダブルクリックで戻す', 'ドラッグでボタンの高さを変更、ダブルクリックで戻す'],
  en: ['Drag to resize the sidebar, double-click to reset', 'Drag to change the button height, double-click to reset'],
} as const
const [SIDEBAR, PADS] = LABELS['zh-TW']

test.use({ viewport: { width: 1240, height: 860 } })

const edge = (page: Page, name: string) => page.getByRole('separator', { name })
const sidebar = (page: Page) => page.getByRole('complementary')
const pad = (page: Page) => page.locator('[data-pad=micall]')
const sizes = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings.sizes)
const size = async (one: Locator, side: 'width' | 'height') => Math.round((await one.boundingBox())![side])
/** 拿來比較的按鈕只占一列。 */
const rowHeight = (page: Page) => page.locator('.grid').evaluate((grid) => parseFloat(getComputedStyle(grid).gridTemplateRows))

async function drag(page: Page, name: string, dx: number, dy: number) {
  const box = (await edge(page, name).boundingBox())!
  const [x, y] = [box.x + (dx ? 0 : 200), box.y + (dx ? 200 : 0)]
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dx, y + dy, { steps: 5 })
  return () => page.mouse.up()
}

const openSidebar = async (panel: { startEditing: () => Promise<void> }, page: Page) => {
  await panel.startEditing()
  await pad(page).click()
}

test('側欄_拖曳時先顯示，放開才存檔；其他內容讓出相同的寬度，每一種側欄都一樣寬', async ({ panel, page }) => {
  await openSidebar(panel, page)
  expect(await size(sidebar(page), 'width')).toBe(250)
  const release = await drag(page, SIDEBAR, -100, 0)
  await expect.poll(() => size(sidebar(page), 'width')).toBe(350)
  expect(await sizes(page)).toEqual({ sidebar: null, padRow: null })
  await release()
  await expect.poll(() => sizes(page)).toEqual({ sidebar: 350, padRow: null })
  const main = (await page.locator('main').boundingBox())!
  expect(Math.round(main.x + main.width)).toBe(Math.round((await sidebar(page).boundingBox())!.x))
  await page.locator('[data-cell]').first().click()
  expect(await size(sidebar(page), 'width')).toBe(350)
})

test('側欄_最寬與最窄、方向鍵，雙擊恢復預設', async ({ panel, page }) => {
  await openSidebar(panel, page)
  await (await drag(page, SIDEBAR, -800, 0))()
  await expect.poll(() => size(sidebar(page), 'width')).toBe(600)
  await (await drag(page, SIDEBAR, 500, 0))()
  await expect.poll(() => size(sidebar(page), 'width')).toBe(250)
  await edge(page, SIDEBAR).press('ArrowLeft')
  await edge(page, SIDEBAR).press('ArrowLeft')
  await expect.poll(() => size(sidebar(page), 'width')).toBe(270)
  await edge(page, SIDEBAR).press('ArrowRight')
  await expect.poll(() => sizes(page)).toMatchObject({ sidebar: 260 })
  await expect(edge(page, SIDEBAR)).toHaveAttribute('aria-valuenow', '260')
  await edge(page, SIDEBAR).dblclick({ position: { x: 0, y: 200 } })
  await expect.poll(() => sizes(page)).toMatchObject({ sidebar: null })
  expect(await size(sidebar(page), 'width')).toBe(250)
})

test('側欄_視窗縮小時跟著縮小而不改設定，放大後恢復；改放底部時沒有邊線', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.panel.resize('sidebar', 500)
    window.useLayout('tabs')
  })
  await openSidebar(panel, page)
  await expect.poll(() => size(sidebar(page), 'width')).toBe(500)
  await page.setViewportSize({ width: 760, height: 860 })
  await expect.poll(() => size(sidebar(page), 'width')).toBeLessThan(400)
  const narrow = await size(sidebar(page), 'width')
  await edge(page, SIDEBAR).press('ArrowLeft')
  expect(await size(sidebar(page), 'width')).toBe(narrow)
  await page.setViewportSize({ width: 500, height: 860 })
  await expect(edge(page, SIDEBAR)).toBeHidden()
  await page.setViewportSize({ width: 1240, height: 860 })
  await expect.poll(() => size(sidebar(page), 'width')).toBe(500)
  expect(await sizes(page)).toMatchObject({ sidebar: 500 })
})

for (const layout of ['list', 'tabs', 'flow']) {
  test(`按鈕區_${layout} 平常與編輯時都能拖，每列一樣高，推桿區讓出空間`, async ({ panel, page }) => {
    await page.evaluate((to) => window.useLayout(to), layout)
    expect(await rowHeight(page)).toBe(42)
    const before = await size(page.locator('main .frame').first(), 'height')
    const top = (await edge(page, PADS).boundingBox())!.y
    const release = await drag(page, PADS, 0, -60)
    await expect.poll(async () => Math.abs(top - 60 - (await edge(page, PADS).boundingBox())!.y)).toBeLessThanOrEqual(2)
    expect(await sizes(page)).toMatchObject({ padRow: null })
    await release()
    const height = await rowHeight(page)
    expect(height).toBeGreaterThan(42)
    await expect.poll(() => sizes(page)).toMatchObject({ padRow: height })
    expect(await size(page.locator('main .frame').first(), 'height')).toBeLessThan(before)
    await panel.startEditing()
    expect(await rowHeight(page)).toBe(height)
    await (await drag(page, PADS, 0, -30))()
    const taller = await rowHeight(page)
    expect(taller).toBeGreaterThan(height)
    await page.getByRole("button", { name: "完成" }).click()
    expect(await rowHeight(page)).toBe(taller)
  })
}

test('按鈕區_最高與最矮、方向鍵，雙擊恢復預設，收合時沒有邊線', async ({ page }) => {
  await page.setViewportSize({ width: 1240, height: 1400 })
  await (await drag(page, PADS, 0, -900))()
  await expect.poll(() => rowHeight(page)).toBe(120)
  await (await drag(page, PADS, 0, 700))()
  await expect.poll(() => rowHeight(page)).toBe(42)
  await edge(page, PADS).press('ArrowUp')
  await expect.poll(() => rowHeight(page)).toBeGreaterThan(42)
  await edge(page, PADS).press('ArrowDown')
  await expect.poll(() => rowHeight(page)).toBe(42)
  await edge(page, PADS).press('ArrowUp')
  await edge(page, PADS).dblclick({ position: { x: 200, y: 0 } })
  await expect.poll(() => sizes(page)).toMatchObject({ padRow: null })
  expect(await rowHeight(page)).toBe(42)
  await page.getByRole('button', { name: '按鈕', exact: true }).click()
  await expect(edge(page, PADS)).toHaveCount(0)
})

test('按鈕區_視窗縮小時跟著縮小而不改設定，不會因此要捲動，放大後恢復', async ({ page }) => {
  await page.evaluate(() => window.panel.resize('padRow', 120))
  for (const layout of ['list', 'tabs', 'flow']) {
    await page.evaluate((to) => window.useLayout(to), layout)
    for (const height of [860, 600, 480]) {
      await page.setViewportSize({ width: 1240, height })
      await page.waitForTimeout(100)
      expect(await page.locator('main').evaluate((main) => main.scrollHeight - main.clientHeight), `${layout} ${height}`).toBe(0)
    }
    expect(await rowHeight(page)).toBeLessThan(120)
    await edge(page, PADS).press('ArrowUp')
    expect(await sizes(page)).toMatchObject({ padRow: 120 })
  }
  await page.setViewportSize({ width: 1240, height: 1400 })
  await expect.poll(() => rowHeight(page)).toBe(120)
})

test('從按鈕上緣拖過按鈕_不觸發任何按鈕', async ({ page }) => {
  await page.evaluate(() => {
    const { request } = window.fakeCore
    window.pressed = []
    window.fakeCore.request = ((method: string, params: never) => {
      if (method.startsWith('pad.')) window.pressed.push(method)
      return request.call(window.fakeCore, method as never, params)
    }) as typeof request
  })
  await (await drag(page, PADS, 0, -80))()
  await (await drag(page, PADS, 0, 120))()
  expect(await page.evaluate(() => window.pressed)).toEqual([])
  await expect(page.locator('.grid')).toBeVisible()
  // 確認真的按下時記得到
  await pad(page).click()
  await expect.poll(() => page.evaluate(() => window.pressed.length)).toBeGreaterThan(0)
})

test('四種語言_邊線都有名稱', async ({ panel, page }) => {
  await openSidebar(panel, page)
  for (const [language, names] of Object.entries(LABELS)) {
    await page.evaluate((to) => window.panel.updateSettings({ language: to as 'en' }), language)
    for (const name of names) await expect(edge(page, name)).toBeVisible()
  }
})

declare global {
  interface Window {
    pressed: string[]
  }
}
