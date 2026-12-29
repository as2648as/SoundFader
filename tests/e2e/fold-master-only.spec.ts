/** 只有總輸出的群組：固定是收合後的樣子，不能收合或展開；有了其他推桿才依存的狀態顯示。 */
import type { Page } from '@playwright/test'
import { arranged, card, chooseLayout, expect, findProblems, grip, overview, places, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const PHONE = ['f11', 'f12', 'f13']
const title = (page: Page, id: string) => card(page, id).getByRole('heading')
const arrow = (page: Page, id: string) => card(page, id).locator('[aria-expanded]')
/** 使用者隱藏或重新顯示「手機」的全部來源推桿。 */
const hideSources = (page: Page, hidden: boolean) =>
  page.evaluate(async ([ids, on]) => {
    for (const id of ids) await window.fakeCore.request('fader.update', { id, hidden: on })
  }, [PHONE, hidden] as const)
const savedFolds = (page: Page) =>
  page.evaluate(async () => {
    const { groups, groupOrder } = await window.fakeCore.request('state.get', {})
    return groupOrder.filter((id) => groups[id].folded)
  })
const note = (page: Page) => page.getByRole('paragraph').filter({ hasText: '展開到這裡' })

for (const layout of ['fill', 'pack', 'side', 'grid'] as const) {
  for (const direction of ['vertical', 'horizontal'] as const) {
    test(`${layout} ${direction}_沒有箭頭與數量，點標題沒有作用，其他群組照常收合`, async ({ page }) => {
      await overview(page, direction)
      await chooseLayout(page, layout)
      await hideSources(page, true)
      await arranged(page)
      const before = await places(page)
      await expect(arrow(page, 'phone')).toHaveCount(0)
      await expect(card(page, 'phone')).toHaveAttribute('data-folded')
      await expect(card(page, 'phone')).toHaveAccessibleName('手機')
      await expect(title(page, 'phone')).toHaveText('手機')
      await title(page, 'phone').click()
      expect(await places(page)).toEqual(before)
      expect(await savedFolds(page)).toEqual([])
      expect(await findProblems(page)).toEqual([])
      // 和收合後的群組一樣高
      await title(page, 'win').click()
      const { win, phone } = await places(page)
      expect(phone.height).toBe(win.height)
      expect(await savedFolds(page)).toEqual(['win'])
      expect(await findProblems(page)).toEqual([])
    })
  }
}

test('右鍵選單_沒有自己的收合與展開；收合其他與全部展開略過它，選單的其他項目不變', async ({ page }) => {
  await overview(page, 'vertical')
  await hideSources(page, true)
  const sent = await recordRequests(page)
  await title(page, 'phone').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: /^(折疊|展開)群組$/ })).toHaveCount(0)
  await expect(page.getByRole('menuitemcheckbox', { name: /隱藏輸出/ })).toBeVisible()
  await page.getByRole('menuitem', { name: '收合其他輸出' }).click()
  await expect.poll(() => savedFolds(page)).toEqual(['dac', 'win', 'vmic'])
  await title(page, 'dac').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '展開全部輸出' }).click()
  await expect.poll(() => savedFolds(page)).toEqual([])
  const changed = (await sent.jsonValue()).filter(({ method }) => method === 'group.update').map(({ params }) => (params as { id: string }).id)
  expect(changed).toEqual(['dac', 'win', 'vmic', 'dac', 'win', 'vmic'])
})

test('只剩一個群組有來源推桿_選單沒有收合其他與全部展開', async ({ page }) => {
  await overview(page, 'vertical')
  await page.evaluate(async () => {
    for (const { id, master, group } of Object.values(window.panel.snapshot.faders)) {
      if (!master && group !== 'dac') await window.fakeCore.request('fader.update', { id, hidden: true })
    }
  })
  await title(page, 'dac').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '收合輸出' })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: /其他群組|全部群組/ })).toHaveCount(0)
})

test('來源推桿消失再出現_依存的狀態顯示；編輯版面時隱藏的推桿也算', async ({ panel, page }) => {
  await overview(page, 'vertical')
  await chooseLayout(page, 'side')
  await arranged(page)
  const open = await places(page)
  await hideSources(page, true)
  await expect(card(page, 'phone')).toHaveAttribute('data-form', 'line')
  await panel.startEditing()
  await expect(card(page, 'phone')).toHaveAttribute('data-form', 'strips')
  await expect(arrow(page, 'phone')).toHaveAttribute('aria-expanded', 'true')
  await page.getByRole('button', { name: '完成' }).click()
  await expect(card(page, 'phone')).toHaveAttribute('data-form', 'line')
  await hideSources(page, false)
  await expect(arrow(page, 'phone')).toHaveAttribute('aria-expanded', 'true')
  expect(await places(page)).toEqual(open)

  // 先收合再消失
  await arrow(page, 'phone').press('Enter')
  await hideSources(page, true)
  await expect(arrow(page, 'phone')).toHaveCount(0)
  await hideSources(page, false)
  await expect(arrow(page, 'phone')).toHaveAttribute('aria-expanded', 'false')
})

test('收合側欄_側欄裡沒有可以展開的群組時沒有說明，有的時候才有', async ({ page }) => {
  await overview(page, 'vertical')
  await chooseLayout(page, 'side')
  await page.evaluate(async () => {
    for (const { id, master } of Object.values(window.panel.snapshot.faders)) {
      if (!master) await window.fakeCore.request('fader.update', { id, hidden: true })
    }
  })
  await arranged(page)
  expect(new Set(Object.values(await places(page)).map(({ x }) => x))).toEqual(new Set([0]))
  await expect(note(page)).toHaveCount(0)
  await hideSources(page, false)
  await expect(card(page, 'phone')).toHaveAttribute('data-form', 'strips')
  await title(page, 'phone').click()
  await expect(note(page)).toBeVisible()
})

test('編輯版面_只有總輸出的群組仍可拖曳排序與編輯總輸出', async ({ panel, page }) => {
  await overview(page, 'horizontal')
  await page.evaluate(() => {
    for (const id of ['f11', 'f12', 'f13']) window.fakeCore.change('faders', id, { availability: 'absent', listed: false })
  })
  await panel.startEditing()
  await expect(arrow(page, 'phone')).toHaveCount(0)
  await grip(page, 'phone').press('ArrowUp')
  await expect.poll(async () => (await panel.core()).groupOrder).toEqual(['dac', 'win', 'phone', 'vmic'])
  await page.evaluate(() => window.panel.editor.openChannel('phone'))
  await expect(panel.inspector()).toBeVisible()
})
