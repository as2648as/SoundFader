/** 排法分區：外框與標題由主程式畫。 */
import type { Page } from '@playwright/test'
import type { Result } from '../../ui/layout-plugins/api.ts'
import { openWithHooks } from './fake-layouts.ts'
import { arranged, card, expect, findProblems, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 1500 } })

/** 前兩組一區，第三組一區，其他的不分區。 */
function finish({ boxes }: Result): Result {
  const [title, pad] = [28, 10]
  const ids = Object.keys(boxes)
  const parts = [
    { id: 'live', title: { en: 'Live', 'zh-TW': '直播' }, ids: ids.slice(0, 2) },
    { id: 'game', title: { en: 'Everything that belongs to the game and nothing else' }, ids: ids.slice(2, 3) },
  ]
  const width = Math.max(...ids.map((id) => boxes[id].width)) + 2 * pad
  let y = 0
  const sections = parts.map((part) => {
    const top = y
    y += title
    for (const id of part.ids) {
      boxes[id] = { ...boxes[id], x: pad, y }
      y += boxes[id].height + pad
    }
    const section = { id: part.id, title: part.title, x: 0, y: top, width, height: y - top }
    y += pad
    return section
  })
  for (const id of ids.slice(3)) {
    boxes[id] = { ...boxes[id], y }
    y += boxes[id].height + pad
  }
  return { height: y, boxes, sections }
}

const zones = (page: Page) => page.locator('[data-section]')

test('分區_外框包住群組且不蓋到標題，標題依語言顯示，螢幕閱讀器知道群組在哪一區', async ({ page }) => {
  await openWithHooks(page, 'vertical', `{ finish: ${finish} }`)
  await expect(zones(page).getByRole('heading')).toHaveText(['直播', 'Everything that belongs to the game and nothing else'])
  expect(await findProblems(page)).toEqual([])
  const inside = await page.evaluate(() =>
    [...document.querySelectorAll('[data-section]')].map((zone) => {
      const [frame, title] = [zone, zone.querySelector('h2')!].map((one) => one.getBoundingClientRect())
      return [...document.querySelectorAll<HTMLElement>('.card')]
        .filter((one) => {
          const box = one.getBoundingClientRect()
          return box.left > frame.left && box.right < frame.right && box.top >= title.bottom && box.bottom < frame.bottom
        })
        .map((one) => one.dataset.group)
    }),
  )
  expect(inside).toEqual([['dac', 'win'], ['vmic']])
  await expect(card(page, 'win')).toHaveAccessibleDescription('直播')
  await expect(card(page, 'phone')).toHaveAccessibleDescription('')

  await page.evaluate(() => window.panel.updateSettings({ language: 'ja' }))
  await expect(zones(page).first().getByRole('heading')).toHaveText('Live')
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/flow' }))
  await expect(zones(page)).toHaveCount(0)
})

test('折疊群組_外框跟著播放動畫；群組不播放動畫時，外框也直接到定位', async ({ page }) => {
  await openWithHooks(page, 'horizontal', `{ finish: ${finish} }`)
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  const height = () => zones(page).first().evaluate((one: HTMLElement) => one.offsetHeight)
  const before = await height()
  // 在改變後的同一格裡讀，動畫才不會先播完
  const moving = await page.evaluate(async () => {
    window.panel.setFolded(['win'], true)
    await new Promise((done) => requestAnimationFrame(done))
    return [...document.querySelectorAll('[data-section]')].filter((one) => one.getAnimations().length > 0).length
  })
  expect(moving).toBe(2)
  await arranged(page)
  const folded = await height()
  expect(folded).toBeLessThan(before)
  const still = await page.evaluate(async () => {
    await window.fakeCore.request('fader.update', { id: 'f1', hidden: true })
    await new Promise((done) => requestAnimationFrame(done))
    return [...document.querySelectorAll('[data-section]')].filter((one) => one.getAnimations().length > 0).length
  })
  expect(still).toBe(0)
  expect(await height()).toBeLessThan(folded)
})
