import { describe, expect, test } from 'vitest'
import type { Json } from '../../../ui/layout-plugins/api.ts'
import type { HostState } from '../../../ui/layout-plugins/view.ts'
import { foldedOf, mainChoices, outputsOf, toggled } from './shown.ts'

/** 輸出 → 它的推桿；`m` 開頭是總輸出。 */
function hostOf(groups: Record<string, string[]>, main: string | null, not: { idle?: string[]; missing?: string[] } = {}) {
  const faders = Object.values(groups).flat().map((id) => [
    id,
    { id, master: id.startsWith('m'), idle: not.idle?.includes(id) ?? false, missing: not.missing?.includes(id) ?? false },
  ])
  return {
    groups: Object.entries(groups).map(([id, faders]) => ({ id, faders })),
    faders: Object.fromEntries(faders),
    main: main && { group: main, option: null },
    options: [],
  } as unknown as HostState
}
const listed = (host: HostState) => outputsOf(host).map(({ group, playing }) => [group.id, ...playing.map(({ id }) => id)])

describe('列出的輸出', () => {
  const groups = { a: ['ma', 'a1'], b: ['mb', 'b1', 'b2'], c: ['mc', 'c1'] }

  test('主要輸出在最上面，其他的有程式在播放才列出', () => {
    expect(listed(hostOf(groups, 'b', { idle: ['b2', 'c1'] }))).toEqual([['b', 'b1'], ['a', 'a1']])
  })

  test('主要輸出沒有程式在播放_仍然列出', () => {
    expect(listed(hostOf(groups, 'a', { idle: ['a1', 'b1', 'b2'], missing: ['c1'] }))).toEqual([['a']])
  })

  test('沒有主要輸出_只有正在播放的', () => {
    expect(listed(hostOf(groups, null, { idle: ['a1', 'c1'] }))).toEqual([['b', 'b1', 'b2']])
  })
})

describe('換主要輸出', () => {
  const items = [{ id: 'auto', group: null }, { id: 'one', group: 'a' }, { id: 'two', group: 'b' }]
  const host = (items: object[], option: string | null = 'x/main') => ({ main: { group: 'a', option }, options: [{ id: 'x/main', items }] }) as unknown as HostState

  test('只列出代表輸出的項目', () => {
    expect(mainChoices(host(items))?.items.map(({ id }) => id)).toEqual(['one', 'two'])
  })

  test('沒有別的可以選，或沒有插件標示_不能換', () => {
    expect(mainChoices(host(items.slice(0, 2)))).toBeNull()
    expect(mainChoices(host(items, null))).toBeNull()
  })
})

test('收合與展開_其他輸出與已經拔除的都留著', () => {
  expect(toggled(['gone', 'a'], 'b')).toEqual(['gone', 'a', 'b'])
  expect(toggled(['gone', 'a', 'b'], 'a')).toEqual(['gone', 'b'])
})

test.each<Json>([null, 'a', [], { folded: 'a' }, { version: 2 }])('看不懂的收合紀錄 %j_都不收合', (data) => {
  expect(foldedOf(data)).toEqual([])
})
