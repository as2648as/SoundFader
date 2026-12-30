import { expect, test } from 'vitest'
import { fadersOf, splitFaders } from './group-faders.ts'

const channel = (id: string, change = {}) => ({
  id,
  isMaster: false,
  muted: false,
  soloed: false,
  idle: false,
  missing: null,
  hidden: false,
  ...change,
})
const master = channel('out', { isMaster: true })
const group = (channels: ReturnType<typeof channel>[], change = {}) => ({ folded: false, absent: false, channels, ...change })
const ids = (channels: { id: string }[]) => channels.map(({ id }) => id)

test('折疊的群組_只顯示總輸出，其餘都算看不到', () => {
  const channels = [channel('a'), master, channel('b')]
  const split = (folded: boolean) => {
    const { shown, concealed } = splitFaders(group(channels, { folded }))
    return [ids(shown), ids(concealed)]
  }
  expect(split(false)).toEqual([['a', 'out', 'b'], []])
  expect(split(true)).toEqual([['out'], ['a', 'b']])
})

test('排法挑選推桿_依它的順序，沒挑的算看不到；編輯時列出的隱藏推桿仍接在最後', () => {
  const channels = [channel('a'), channel('b'), master, channel('c', { hidden: true })]
  const split = (folded: boolean, picked: string[]) => {
    const { shown, concealed, masterOnly } = splitFaders(group(channels, { folded }), picked)
    return [ids(shown), ids(concealed), masterOnly]
  }
  expect(split(false, ['out', 'b'])).toEqual([['out', 'b', 'c'], ['a'], false])
  expect(split(true, ['out', 'a'])).toEqual([['out', 'a'], ['b', 'c'], false])
  expect(split(true, ['out'])).toEqual([['out'], ['a', 'b', 'c'], true])
  // 剛移除的推桿，排法還沒重新挑選
  expect(split(false, ['gone', 'a'])).toEqual([['a', 'c'], ['b', 'out'], false])
})

test('交給排法的推桿_依畫面順序，折疊時仍列出全部，不含使用者隱藏的', () => {
  const channels = [channel('b'), channel('a', { hidden: true }), master, channel('c')]
  for (const folded of [false, true]) expect(ids(fadersOf(group(channels, { folded })))).toEqual(['b', 'out', 'c'])
})

test('交給排法的推桿_只有開關類的狀態', () => {
  const plain = { master: false, muted: false, soloed: false, idle: false, missing: false }
  const channels = [
    // 沒有靜音功能的推桿
    channel('a', { muted: null, soloed: true, db: -12, title: 'Chat' }),
    channel('b', { muted: true, idle: true }),
    channel('c', { missing: 'removed' }),
    channel('d', { missing: 'unlinked' }),
    master,
  ]
  expect(fadersOf(group(channels))).toEqual([
    { ...plain, id: 'a', soloed: true },
    { ...plain, id: 'b', muted: true, idle: true },
    { ...plain, id: 'c', missing: true },
    { ...plain, id: 'd', missing: true },
    { ...plain, id: 'out', master: true },
  ])
  expect(fadersOf(group([master], { absent: true }))).toEqual([{ ...plain, id: 'out', master: true, missing: true }])
})
