/** 排法自行處理折疊，以及自己的動作。 */
import type { Page } from '@playwright/test'
import type { Action, Change, Input } from '../../ui/layout-plugins/api.ts'
import { openWithHooks } from './fake-layouts.ts'
import { arranged, card, expect, findProblems, openLayouts, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const title = (page: Page, id: string) => card(page, id).getByRole('heading')
const arrow = (page: Page, id: string) => card(page, id).locator('[aria-expanded]')

/** 一次只展開一組；動作把群組或整個排法標記起來。 */
function change({ groups }: Input, action: Action): Change {
  if (action.kind === 'action') {
    if (action.key === 'fold-all') return { folded: Object.fromEntries(groups.map(({ id }) => [id, true])), shared: { calm: true } }
    return { data: { [action.id!]: 'marked' } }
  }
  if (action.kind !== 'toggle') return {}
  if (action.id === 'phone') return {}
  if (action.id === 'vmic') throw new Error('測試')
  // 收到不認得的群組時會折疊其他群組，測試才看得出來
  const folded = groups.find(({ id }) => id === action.id)?.folded ?? true
  return { folded: Object.fromEntries(groups.map(({ id }) => [id, id === action.id ? !folded : true])) }
}

const hooks = `{
  edit: { toggle: true, move: 'order' },
  actions: [
    { key: 'mark', label: { en: 'Mark', 'zh-TW': '標記這組' }, scope: 'group' },
    { key: 'tidy', label: { en: 'Tidy', 'zh-TW': '整理這組' }, scope: 'group', edit: true },
    { key: 'fold-all', label: { en: 'Fold all', 'zh-TW': '全部收起來' }, scope: 'overview' },
  ],
  change: ${change},
}`

const folded = (page: Page) =>
  page.evaluate(async () => {
    const { groups, groupOrder } = await window.fakeCore.request('state.get', {})
    return groupOrder.filter((id) => groups[id].folded)
  })
const arranges = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => method.startsWith('group.')).map(({ params }) => params)

test.beforeEach(({ page }) => openWithHooks(page, 'horizontal', hooks))

test('點標題、鍵盤與選單折疊_都由排法決定，一次送出', async ({ page }) => {
  const sent = await recordRequests(page)
  await title(page, 'win').click()
  await expect.poll(() => folded(page)).toEqual(['dac', 'win', 'vmic', 'phone'])
  await arrow(page, 'dac').press('Enter')
  await expect.poll(() => folded(page)).toEqual(['win', 'vmic', 'phone'])
  await expect(card(page, 'dac').locator('[data-channel]')).toHaveCount(5)
  await title(page, 'win').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '展開輸出' }).click()
  await expect.poll(() => folded(page)).toEqual(['dac', 'vmic', 'phone'])
  expect(await arranges(sent)).toEqual([
    { layout: 'soundfader.layouts/test-hooks', data: {}, folded: { dac: true, win: true, vmic: true, phone: true } },
    { layout: 'soundfader.layouts/test-hooks', data: {}, folded: { dac: false, win: true, vmic: true, phone: true } },
    { layout: 'soundfader.layouts/test-hooks', data: {}, folded: { dac: true, win: false, vmic: true, phone: true } },
  ])
  expect(await findProblems(page)).toEqual([])
})

test('排法決定不變_不送出；算不出來時主程式照原本的方式折疊', async ({ page }) => {
  const sent = await recordRequests(page)
  await title(page, 'phone').click()
  await arranged(page)
  expect(await arranges(sent)).toEqual([])
  expect(await folded(page)).toEqual([])
  await title(page, 'vmic').click()
  await expect.poll(() => folded(page)).toEqual(['vmic'])
})

test('點只有總輸出的群組_排法不會收到動作，其他群組不受影響', async ({ page }) => {
  await page.evaluate(async () => {
    for (const id of ['f5', 'f6', 'f7', 'f8']) await window.fakeCore.request('fader.update', { id, hidden: true })
  })
  await expect(arrow(page, 'win')).toHaveCount(0)
  const sent = await recordRequests(page)
  await title(page, 'win').click()
  await arranged(page)
  expect(await arranges(sent)).toEqual([])
})

test('編輯版面時隱藏的群組_不交給排法，仍可以折疊，也沒有排法的動作', async ({ panel, page }) => {
  await panel.startEditing()
  await page.evaluate(() => window.panel.editor.setHidden('win', true))
  await arranged(page)
  await title(page, 'win').click()
  await expect.poll(() => folded(page)).toEqual(['win'])
  await title(page, 'win').click({ button: 'right' })
  await expect(page.getByRole('menu')).toBeVisible()
  await expect(page.getByRole('menuitem', { name: '標記這組' })).toHaveCount(0)
})

test('跳到折疊群組裡的推桿_由排法展開；排法不展開時主程式直接展開', async ({ panel, page }) => {
  await page.evaluate(() => window.panel.setFolded(['dac', 'win', 'vmic', 'phone'], true))
  await page.evaluate(() => window.panel.editor.openChannel('f2'))
  await expect(panel.channel('f2')).toBeVisible()
  await expect.poll(() => folded(page)).toEqual(['win', 'vmic', 'phone'])
  const inPhone = await page.evaluate(() => window.panel.groups.find(({ id }) => id === 'phone')!.channels.find(({ isMaster }) => !isMaster)!.id)
  await page.evaluate((id) => window.panel.editor.openChannel(id), inPhone)
  await expect(panel.channel(inPhone)).toBeVisible()
})

test('只在編輯時列出的群組動作_進入編輯才出現在右鍵選單', async ({ panel, page }) => {
  const tidy = page.getByRole('menuitem', { name: '整理這組' })
  await title(page, 'win').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '標記這組' })).toBeVisible()
  await expect(tidy).toHaveCount(0)
  await page.keyboard.press('Escape')
  await panel.startEditing()
  await title(page, 'win').click({ button: 'right' })
  await expect(tidy).toBeVisible()
})

test('群組的動作在右鍵選單_整體的在排法面板，不用進入編輯，執行後存檔', async ({ panel, page }) => {
  await title(page, 'win').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '全部收起來' })).toHaveCount(0)
  await page.getByRole('menuitem', { name: '標記這組' }).click()
  await expect(page.getByRole('menu')).toHaveCount(0)
  const { groups } = await panel.core()
  expect([groups.win.layoutData, groups.dac.layoutData]).toEqual([{ 'soundfader.layouts/test-hooks': 'marked' }, {}])

  const popup = await openLayouts(page)
  await expect(popup.getByRole('button', { name: '標記這組' })).toHaveCount(0)
  await popup.getByRole('button', { name: '全部收起來' }).click()
  await expect.poll(() => folded(page)).toEqual(['dac', 'win', 'vmic', 'phone'])
  expect((await panel.core()).layoutShared).toEqual({ 'soundfader.layouts/test-hooks': { calm: true } })
  // 換成別種排法就沒有這些動作
  await popup.getByRole('button', { name: '依序排列', exact: true }).click()
  await expect(popup.getByRole('button', { name: '全部收起來' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await title(page, 'win').click()
  await expect.poll(() => folded(page)).toEqual(['dac', 'vmic', 'phone'])
})
