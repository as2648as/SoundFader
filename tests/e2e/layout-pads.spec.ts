/** 只算位置的排法自己決定自訂按鈕區放在哪裡 (`pads: 'own'`)。 */
import type { Page } from '@playwright/test'
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { openWithExternal } from './fake-layouts.ts'
import { arranged, expect, findProblems, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

/** 按鈕區在最上面，群組一列一組接在下面。 */
const top = () => {
  const layout: LayoutPlugin = {
    api: 1,
    id: 'top',
    name: { en: 'Top' },
    icon: '',
    pads: 'own',
    arrange({ area, gap, groups, pads }) {
      const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
      let y = pads ? pads.height + gap : 0
      for (const { id, forms } of groups) {
        const { height } = forms.rows!.natural
        boxes[id] = { x: 0, y, width: area.width, height, form: 'rows' }
        y += height + gap
      }
      return { height: y, boxes, ...(pads && { pads: { x: 0, y: 0, width: area.width, height: pads.height } }) }
    },
  }
  window.externalLayouts = [layout]
}

/** 按鈕區與第一個群組在主畫面的位置。 */
const places = async (page: Page) => {
  await arranged(page)
  return page.evaluate(() => {
    const box = (selector: string) => document.querySelector(selector)?.getBoundingClientRect()
    const [pads, card] = [box('[data-pads-box]'), box('.card')!]
    return { pads: pads && pads.height > 0 ? [Math.round(pads.top), Math.round(pads.bottom)] : null, card: Math.round(card.top) }
  })
}

test('按鈕區在排法決定的位置並可以操作，收合後群組跟著移動', async ({ panel, page }) => {
  await openWithExternal(page, `(${top})()`, 'top')
  await panel.pad('listen').waitFor()
  const open = await places(page)
  expect(open.card - open.pads![1]).toBe(10)
  expect(await findProblems(page)).toEqual([])
  await expect(page.locator('[data-pad=listen]')).toHaveCount(1)
  await panel.pad('listen').click()
  await expect(page.getByRole('menu')).toBeVisible()
  await page.keyboard.press('Escape')

  await page.getByRole('button', { name: '按鈕', expanded: true }).click()
  await expect.poll(async () => (await places(page)).card).toBeLessThan(open.card)
  const shut = await places(page)
  expect(shut.card - shut.pads![1]).toBe(10)
  await page.getByRole('button', { name: '按鈕', expanded: false }).click()
  await expect.poll(() => places(page)).toEqual(open)
})

test('沒有按鈕時不留空間，進入編輯後出現可以新增的格子', async ({ panel, page }) => {
  await openWithExternal(page, `(${top})()`, 'top')
  await page.evaluate(async () => {
    for (const { id } of window.panel.pads) await window.fakeCore.request('pad.remove', { id })
  })
  await expect(page.locator('[data-pad]')).toHaveCount(0)
  const empty = await places(page)
  expect(empty.pads).toBeNull()
  await panel.startEditing()
  await expect(page.getByRole('button', { name: /在這一格新增按鈕/ }).first()).toBeVisible()
  const editing = await places(page)
  expect(editing.card - editing.pads![1]).toBe(10)
  expect(editing.card).toBeGreaterThan(empty.card)
})

test('隱藏全部輸出_沒有群組可以排列，按鈕仍在並可操作', async ({ panel, page }) => {
  await openWithExternal(page, `(${top})()`, 'top')
  await page.evaluate(async () => {
    for (const { id } of window.panel.groups) await window.fakeCore.request('group.update', { id, hidden: true })
  })
  await expect(page.getByText('所有輸出都已隱藏')).toBeVisible()
  await expect(page.locator('[data-pad=listen]')).toHaveCount(1)
  await panel.pad('listen').click()
  await expect(page.getByRole('menu')).toBeVisible()
})

test('排不出來時改用備用的排法_按鈕區移到群組下面，仍可操作', async ({ panel, page }) => {
  await openWithExternal(page, `(${top})(); window.externalLayouts[0].arrange = () => { throw new Error('測試') }`, 'top')
  await expect(page.getByRole('status').filter({ hasText: '排不出' })).toBeVisible()
  await arranged(page)
  expect(await findProblems(page)).toEqual([])
  await panel.pad('listen').scrollIntoViewIfNeeded()
  await panel.pad('listen').click()
  await expect(page.getByRole('menu')).toBeVisible()
})
