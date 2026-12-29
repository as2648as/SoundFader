/** 單獨替某一支推桿指定樣式：指定的方式，以及同一個畫面混用時的排列與操作。 */
import type { Page } from '@playwright/test'
import { chooseLayout, expect, painted, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const KNOB = 'soundfader.styles/knob'
const styles = async (page: Page) =>
  page.evaluate(async () => {
    const { faders } = await window.fakeCore.request('state.get', {})
    return Object.fromEntries(Object.values(faders).flatMap(({ id, style }) => (style ? [[id, style]] : [])))
  })

const assign = (page: Page, chosen: Record<string, string | null>) =>
  page.evaluate(async (all) => {
    for (const [id, style] of Object.entries(all)) await window.fakeCore.request('fader.update', { id, style })
  }, chosen)

/** 每支推桿都完整放在群組裡、互不重疊，推桿裡的操作也不互相蓋住。 */
const problems = (page: Page) =>
  page.evaluate(() => {
    const found: string[] = []
    const overlaps = (a: DOMRect, b: DOMRect) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1
    for (const group of document.querySelectorAll<HTMLElement>('.group')) {
      const channels = [...group.querySelectorAll<HTMLElement>('[data-channel]')]
      const inner = { left: group.getBoundingClientRect().left, right: group.getBoundingClientRect().left + group.clientWidth }
      for (const [index, channel] of channels.entries()) {
        const id = channel.dataset.channel!
        const box = channel.getBoundingClientRect()
        const face = channel.querySelector('.body > *')!.getBoundingClientRect()
        if (box.left < inner.left - 1 || (box.right > inner.right + 1 && group.scrollWidth <= group.clientWidth + 1)) found.push(`${id} 超出群組`)
        if (Math.abs(face.height - box.height) > 1 || face.width > box.width + 1) found.push(`${id} 的樣式 ${face.width}x${face.height} 和位置 ${box.width}x${box.height} 不同`)
        for (const other of channels.slice(index + 1)) {
          if (overlaps(box, other.getBoundingClientRect())) found.push(`${id} 和 ${other.dataset.channel} 重疊`)
        }
        const parts = [...channel.querySelectorAll('[role=slider], [aria-pressed], [data-title], [data-level-input]')]
          .map((part) => part.getBoundingClientRect())
          .filter(({ width }) => width > 0)
        for (const [at, part] of parts.entries()) {
          if (parts.slice(at + 1).some((next) => overlaps(part, next))) found.push(`${id} 的操作重疊`)
        }
      }
    }
    return found
  })

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`${direction} 混用三種樣式_各種畫面都不重疊，每一支都能操作`, async ({ page, panel }) => {
    await assign(page, { f1: KNOB, f3: 'soundfader.styles/meter', f6: KNOB, win: KNOB, f9: KNOB })
    await page.evaluate((to) => window.panel.updateSettings({ directions: { single: to, overview: to } }), direction)
    for (const view of ['single', 'overview'] as const) {
      await page.evaluate((to) => window.panel.updateSettings({ view: to }), view)
      for (const layout of view === 'single' ? (['fill'] as const) : (['fill', 'pack', 'side', 'rail', 'grid'] as const)) {
        await chooseLayout(page, layout)
        for (const [width, height] of [[400, 428], [620, 560], [1180, 800]]) {
          await page.setViewportSize({ width, height })
          await painted(page)
          expect(await problems(page), `${view} ${layout} ${width}`).toEqual([])
        }
      }
    }
    await expect(panel.channel('f1').locator('.dial')).toBeVisible()
    await expect(panel.channel('f2').locator('.cap')).toBeVisible()
    await expect(panel.channel('f2').locator('.dial')).toHaveCount(0)
    if (direction === 'vertical') {
      // 旋鈕比較矮，靠下對齊
      const bottoms = await page.locator('[data-group=dac] [data-channel]').evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().bottom)))
      expect(new Set(bottoms).size).toBe(1)
      const [knob, bar] = await Promise.all(['f1', 'f2'].map(async (id) => (await panel.channel(id).boundingBox())!.height))
      expect(knob).toBeLessThan(bar)
    }
    for (const id of ['f1', 'f2', 'f3', 'dac']) {
      const before = (await panel.coreLevel(id)) as number
      await panel.slider(id).press('ArrowDown')
      await expect.poll(() => panel.coreLevel(id)).toBe(before - 1)
      await panel.channel(id).getByRole('button', { name: '靜音' }).click()
      await expect.poll(async () => (await panel.core()).faders[id].mute).toBe(true)
    }
  })
}

test('在右鍵選單指定樣式_只有這一支改變，改全部推桿時不變，可以恢復', async ({ page, panel }) => {
  await panel.channel('f2').click({ button: 'right' })
  const choice = (name: string | RegExp) => page.getByRole('menuitemradio', { name })
  await expect(choice(/跟著全部推桿/)).toBeChecked()
  await choice('旋鈕').click()
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()
  await expect(panel.channel('f1').locator('.dial')).toHaveCount(0)
  expect(await styles(page)).toEqual({ f2: KNOB })

  await page.evaluate(() => window.useStyle('meter'))
  await expect(panel.channel('f1').locator('.first')).toBeVisible()
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()

  await panel.channel('f2').click({ button: 'right' })
  await expect(choice('旋鈕')).toBeChecked()
  await choice(/跟著全部推桿/).click()
  await expect(panel.channel('f2').locator('.first')).toBeVisible()
  expect(await styles(page)).toEqual({})
})

test('總輸出也能單獨指定_在群組的選單與編輯側欄都可以選', async ({ page, panel }) => {
  await panel.channel('dac').click({ button: 'right' })
  await page.getByRole('menuitemradio', { name: '旋鈕' }).click()
  await expect(panel.channel('dac').locator('.dial')).toBeVisible()
  await panel.startEditing()
  await panel.editChannel('dac')
  const field = panel.inspector().getByRole('combobox', { name: '總輸出的樣式' })
  await expect(field).toHaveValue(KNOB)
  await field.selectOption('音量表為主')
  await expect(panel.channel('dac').locator('.first')).toBeVisible()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('combobox', { name: '推桿樣式' }).selectOption('旋鈕')
  await expect(panel.channel('f1').locator('.dial')).toBeVisible()
  expect(await styles(page)).toEqual({ dac: 'soundfader.styles/meter', f1: KNOB })
})

test('指定的樣式找不到_跟著全部推桿顯示，存檔內容保留', async ({ page, panel }) => {
  await assign(page, { f1: 'com.example.gone/neon' })
  await page.evaluate(() => window.useStyle('meter'))
  await expect(panel.channel('f1').locator('.first')).toBeVisible()
  await panel.channel('f1').click({ button: 'right' })
  await expect(page.getByRole('menuitemradio', { name: /com\.example\.gone\/neon/ })).toBeChecked()
  expect(await styles(page)).toEqual({ f1: 'com.example.gone/neon' })
})
