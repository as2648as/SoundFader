import type { Page } from '@playwright/test'
import { expect, painted, test } from './fixtures.ts'

const MATRIX = ['m1', 'dac', 'win', 'vmic', 'm2', 'm3', 'phone']
const WINDOWS = ['ws', 'ws2', 'ws3', 'ws4', 'ws5']

const item = (page: Page, id: string) => page.locator(`[role=tab][data-output=${id}]`)
const shown = (page: Page) =>
  page.locator('[role=tab]').evaluateAll((items) => items.map((one) => (one as HTMLElement).dataset.output!))

test.beforeEach(async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
    window.panel.editor.enter()
  })
})

const place = (page: Page, outputPosition: 'auto' | 'top' | 'left') =>
  page.evaluate((to) => window.useLayout('single', { outputs: to }), outputPosition)

/** 按住一個輸出，移到另一個輸出裡靠後面的位置。 */
async function dragPast(page: Page, from: string, to: string) {
  const [a, b] = [(await item(page, from).boundingBox())!, (await item(page, to).boundingBox())!]
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2)
  await page.mouse.down()
  await page.mouse.move(b.x + b.width * 0.8, b.y + b.height * 0.8, { steps: 8 })
}

for (const [name, outputPosition, width] of [
  ['分頁', 'top', 1400],
  ['清單', 'left', 1180],
  ['只留圖示的清單', 'left', 420],
  ['選擇列展開的清單', 'auto', 620],
] as const) {
  test(`${name}_拖曳後放開才送出，不切換輸出`, async ({ panel, page }) => {
    await page.setViewportSize({ width, height: 900 })
    await place(page, outputPosition)
    if (outputPosition === 'auto') await page.locator('[data-opens=outputs]').click()
    // 視窗變窄後，下一次繪製清單才會跟著變窄
    await painted(page)
    await dragPast(page, 'm1', 'win')
    const order = ['dac', 'win', 'm1', 'vmic', 'm2', 'm3', 'phone', ...WINDOWS]
    await expect.poll(() => shown(page)).toEqual(order)
    expect((await panel.core()).groupOrder).toEqual([...MATRIX, ...WINDOWS])
    await page.mouse.up()
    await expect.poll(async () => (await panel.core()).groupOrder).toEqual(order)
    await expect(item(page, 'dac')).toHaveAttribute('aria-selected', 'true')
    // 放開後的下一次點擊照常切換
    await item(page, 'vmic').click()
    expect(await page.evaluate(() => window.panel.selectedGroup?.id)).toBe('vmic')
  })
}

test('清單有兩個插件_拖出自己那一段時停在最後', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 900 })
  await dragPast(page, 'dac', 'ws3')
  await page.mouse.up()
  const order = ['m1', 'win', 'vmic', 'm2', 'm3', 'phone', 'dac', ...WINDOWS]
  await expect.poll(async () => (await panel.core()).groupOrder).toEqual(order)
})

test('拖曳中按 Esc_恢復順序，仍在編輯且清單沒有收起', async ({ panel, page }) => {
  await page.setViewportSize({ width: 620, height: 900 })
  await page.locator('[data-opens=outputs]').click()
  await dragPast(page, 'm1', 'win')
  await page.keyboard.press('Escape')
  await page.mouse.up()
  expect(await shown(page)).toEqual([...MATRIX, ...WINDOWS])
  expect((await panel.core()).groupOrder).toEqual([...MATRIX, ...WINDOWS])
  await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
})

for (const [outputPosition, key] of [
  ['top', 'Alt+ArrowRight'],
  ['left', 'Alt+ArrowDown'],
] as const) {
  test(`${key}_連續移動並保留焦點，不切換輸出`, async ({ panel, page }) => {
    await page.setViewportSize({ width: 1180, height: 900 })
    await place(page, outputPosition)
    await item(page, 'dac').focus()
    await page.keyboard.press(key)
    await expect.poll(async () => (await panel.core()).groupOrder.slice(0, 4)).toEqual(['m1', 'win', 'dac', 'vmic'])
    await page.keyboard.press(key)
    await expect.poll(async () => (await panel.core()).groupOrder.slice(0, 4)).toEqual(['m1', 'win', 'vmic', 'dac'])
    await expect(item(page, 'dac')).toBeFocused()
  })
}

test('隱藏的輸出_編輯時變淡排在最後且不能移動，完成後不列出', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 900 })
  await page.evaluate(() => window.panel.editor.setHidden('win', true))
  await expect(item(page, 'win')).toHaveCSS('opacity', '0.5')
  const order = ['m1', 'dac', 'vmic', 'm2', 'm3', 'phone', 'win', ...WINDOWS]
  expect(await shown(page)).toEqual(order)
  await item(page, 'win').focus()
  await page.keyboard.press('Alt+ArrowUp')
  await dragPast(page, 'win', 'm1')
  await page.mouse.up()
  expect(await shown(page)).toEqual(order)
  // 隱藏的留在原本的位置，重新顯示後回到那裡
  await item(page, 'm1').focus()
  await page.keyboard.press('Alt+ArrowDown')
  await page.evaluate(() => window.panel.editor.setHidden('win', false))
  await expect.poll(async () => (await panel.core()).groupOrder.slice(0, 4)).toEqual(['dac', 'm1', 'win', 'vmic'])
  await page.evaluate(() => window.panel.editor.setHidden('win', true))
  await page.getByRole('button', { name: '完成' }).click()
  await expect(item(page, 'win')).toHaveCount(0)
})

test('沒有在編輯_拖曳不改變順序', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 900 })
  await page.getByRole('button', { name: '完成' }).click()
  await dragPast(page, 'm1', 'win')
  await page.mouse.up()
  expect((await panel.core()).groupOrder).toEqual([...MATRIX, ...WINDOWS])
})
