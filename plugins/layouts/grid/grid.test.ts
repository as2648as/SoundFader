/** 自由網格特有的行為；所有排法共同的規則在 ../layouts.test.ts。 */
import { expect, test } from 'vitest'
import type { Change, Direction, Form, Group, Input, Sizes } from '../../../ui/layout-plugins/api.ts'
import { grid } from './index.ts'

type Action = Parameters<NonNullable<typeof grid.change>>[1]

/** 寬 1190、間距 10：一欄 100px，一列 48px。 */
const WIDE = { width: 1190, height: 700 }

const sizes = (min: [number, number], natural: [number, number], max: [number, number]): Sizes => ({
  min: { width: min[0], height: min[1] },
  natural: { width: natural[0], height: natural[1] },
  snug: natural[0],
  max: { width: max[0], height: max[1] },
})

/**
 * 和 SoundFader 實際給的大小相同。橫向都佔 4 欄，1、4 支推桿是 3、6 列，折疊後 2 列。
 * 直向都佔 7 列，1、2、3、4、5 支推桿是 2、3、4、5、5 欄，折疊後 2 欄。
 */
const group = (id: string, { count = 4, folded = false, data = null as unknown } = {}): Group => {
  const shown = folded ? 1 : count
  return {
    id,
    folded,
    foldable: true,
    data: data as Group['data'],
    faders: Array.from({ length: count }, (_, index) => ({
      id: `${id}-${index}`,
      master: index === 0,
      muted: false,
      soloed: false,
      idle: false,
      missing: false,
    })),
    shown: Array.from({ length: shown }, (_, index) => `${id}-${index}`),
    forms: folded ? { ...formsOf(1, 84), line: sizes([150, 78], [230, 78], [560, 78]) } : formsOf(count),
    ...(folded && { openForms: formsOf(count) }),
  }
}

/** 顯示 `count` 支推桿時的大小；`only` 是折疊後只有一列的高度。 */
const formsOf = (count: number, only?: number): Group['forms'] => {
  const strips = Math.max(142, 34 + 90 * count)
  const rows = only ?? 58 + 46 * count
  return {
    strips: sizes([only ? 84 : 110, 245], [strips, 339], [strips * 1.45, 560]),
    rows: sizes([150, 84], [340, rows], [560, only ?? rows + 28 * count]),
  }
}

const start = (groups: Group[], { direction = 'horizontal', ...change }: Partial<Input> & { direction?: Direction } = {}): Input => ({
  area: WIDE,
  gap: 10,
  options: { direction },
  groups,
  shared: null,
  pads: null,
  ...change,
})

const turned = (input: Input, direction: Direction): Input => ({ ...input, options: { ...input.options, direction } })

/** 和主程式一樣存檔後再讀回來。 */
const saved = (input: Input, { data = {}, shared }: Change): Input =>
  JSON.parse(
    JSON.stringify({
      ...input,
      shared: shared === undefined ? input.shared : shared,
      groups: input.groups.map((one) => ({ ...one, data: data[one.id] === undefined ? one.data : data[one.id] })),
    }),
  ) as Input

const act = (input: Input, action: Action) => saved(input, grid.change!(input, action))

/** 依序移到指定的格子，排出測試需要的排列。 */
const put = (input: Input, places: Record<string, [number, number]>) =>
  Object.entries(places).reduce((now, [id, [x, y]]) => act(now, { kind: 'move', id, x: x * 100, y: y * 48 }), input)

/** 只改變指定群組的折疊，內容不變；和主程式一樣不經過 `change`。 */
const fold = (input: Input, ...ids: string[]): Input => ({
  ...input,
  groups: input.groups.map((one) => group(one.id, { count: one.faders.length, folded: ids.includes(one.id), data: one.data })),
})

/** 各群組在第幾欄、第幾列。 */
const cells = (input: Input) =>
  Object.fromEntries(
    Object.entries(grid.arrange(input).boxes).map(([id, { x, y }]) => [id, [Math.round((x * 12) / (input.area.width + 10)), y / 48]]),
  )

const boxOf = (input: Input, id: string) => grid.arrange(input).boxes[id]
const forms = (input: Input): Record<string, Form> =>
  Object.fromEntries(Object.entries(grid.arrange(input).boxes).map(([id, { form }]) => [id, form]))

const abcd = () => ['a', 'b', 'c', 'd'].map((id) => group(id))

test('第一次使用_依群組順序從左上角緊密排好', () => {
  expect(cells(start(abcd()))).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 6] })
  const vertical = [group('a', { count: 5 }), group('b', { count: 3 }), group('c', { count: 2 }), group('d', { count: 2 })]
  expect(cells(start(vertical, { direction: 'vertical' }))).toEqual({ a: [0, 0], b: [5, 0], c: [9, 0], d: [0, 7] })
})

test('拖到空位_對齊格線，其他群組不動', () => {
  const input = start(abcd())
  const after = act(input, { kind: 'move', id: 'd', x: 638, y: 505 })
  expect(cells(after)).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [6, 11] })
})

test('拖到區域外面_留在格線內', () => {
  const input = start(abcd())
  expect(cells(act(input, { kind: 'move', id: 'd', x: 5000, y: 600 })).d).toEqual([8, 13])
  expect(cells(act(input, { kind: 'move', id: 'a', x: -900, y: -900 }))).toEqual(cells(input))
})

test('拖到一個大小相同的群組上_兩個對調', () => {
  expect(cells(put(start(abcd()), { d: [4, 0] }))).toEqual({ a: [0, 0], b: [0, 6], c: [8, 0], d: [4, 0] })
})

test('拖到兩個群組上_被擋到的往下讓，沒擋到的不動', () => {
  expect(cells(put(start(abcd()), { d: [2, 0] }))).toEqual({ a: [0, 6], b: [4, 6], c: [8, 0], d: [2, 0] })
})

test('橫向展開_下面緊貼的往下讓，收合後靠回來，旁邊的不動', () => {
  // 移開再移回來，才是使用者排的
  const input = put(start(abcd()), { d: [0, 7] })
  const touching = put(input, { d: [0, 6] })
  for (const now of [touching, start(abcd())]) {
    expect(cells(fold(now, 'a'))).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 2] })
    expect(cells(fold(now))).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 6] })
  }
})

test('收合_刻意留空的群組不動', () => {
  const input = put(start(abcd()), { d: [0, 8] })
  expect(cells(fold(input, 'a')).d).toEqual([0, 8])
})

test('折疊時排好再展開_被擋到的才讓，收合後回到原位與原本的空位', () => {
  const input = put(fold(start(abcd()), 'a'), { d: [0, 4] })
  expect(cells(input)).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 4] })
  expect(cells(fold(input))).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 6] })
  expect(cells(fold(input, 'a'))).toEqual(cells(input))
})

test('直向展開_右邊的往右讓，收合後靠回來', () => {
  const input = put(fold(start([group('a', { count: 3 }), group('b', { count: 3 })], { direction: 'vertical' }), 'a'), { b: [2, 0] })
  expect(cells(input)).toEqual({ a: [0, 0], b: [2, 0] })
  expect(cells(fold(input))).toEqual({ a: [0, 0], b: [4, 0] })
  expect(cells(fold(input, 'a'))).toEqual({ a: [0, 0], b: [2, 0] })
})

test('直向收合_右邊緊貼的靠過來，刻意留空的不動', () => {
  const groups = [group('a', { count: 3 }), group('b', { count: 1 }), group('c', { count: 1 })]
  const input = put(start(groups, { direction: 'vertical' }), { c: [8, 0] })
  expect(cells(input)).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0] })
  expect(cells(fold(input, 'a'))).toEqual({ a: [0, 0], b: [2, 0], c: [8, 0] })
})

test('直向展開_右邊沒有空間的改往下讓', () => {
  const groups = [group('a', { count: 3 }), group('b', { count: 3 }), group('c', { count: 5 })]
  const input = put(fold(start(groups, { direction: 'vertical' }), 'a'), { b: [2, 0], c: [6, 0] })
  expect(cells(input)).toEqual({ a: [0, 0], b: [2, 0], c: [6, 0] })
  // a 變成 4 欄，b 剛好移到第 4 欄，c 放不下 5 欄
  expect(cells(fold(input))).toEqual({ a: [0, 0], b: [4, 0], c: [6, 7] })
})

test('展開下面的群組_先放好的不會被擠走，自己也留在原位', () => {
  const input = put(fold(start([group('a', { count: 3 }), group('b', { count: 3 })], { direction: 'vertical' }), 'a'), { b: [2, 0], a: [0, 3] })
  expect(cells(input)).toEqual({ a: [0, 3], b: [2, 0] })
  expect(cells(fold(input))).toEqual({ a: [0, 3], b: [4, 0] })
})

test('有群組展開時移動別的_被推開的位置不存檔，收合後回到原位', () => {
  const input = fold(put(fold(start(abcd()), 'a'), { d: [0, 4] }))
  const change = grid.change!(input, { kind: 'move', id: 'c', x: 800, y: 480 })
  expect(Object.keys(change.data!)).toEqual(['c'])
  const after = saved(input, change)
  expect(cells(after)).toEqual({ a: [0, 0], b: [4, 0], c: [8, 10], d: [0, 6] })
  expect(cells(fold(after, 'a'))).toEqual({ a: [0, 0], b: [4, 0], c: [8, 10], d: [0, 4] })
})

test('有群組展開時接在被推開的下面_收合後一起靠回來', () => {
  const input = fold(put(fold(start(abcd()), 'a'), { d: [0, 4] }))
  const after = put(input, { c: [0, 12] })
  expect(cells(after)).toEqual({ a: [0, 0], b: [4, 0], c: [0, 12], d: [0, 6] })
  expect(cells(fold(after, 'a'))).toEqual({ a: [0, 0], b: [4, 0], c: [0, 10], d: [0, 4] })
})

test('縮放_對齊格線，寬高不超過內容需要的上下限，擋到的往下讓', () => {
  const input = start(abcd())
  const { width, height } = boxOf(input, 'a')
  expect([width, height]).toEqual([390, 278])
  const resize = (dx: number, dy: number) => act(input, { kind: 'resize', id: 'a', width: width + dx, height: height + dy })
  expect(boxOf(resize(96, 51), 'a')).toMatchObject({ width: 490, height: 326 })
  expect(cells(resize(96, 51))).toEqual({ a: [0, 0], b: [4, 7], c: [8, 0], d: [0, 7] })
  expect(boxOf(resize(9000, 9000), 'a')).toMatchObject({ width: 560, height: 354 })
  expect(boxOf(resize(-9000, -9000), 'a')).toMatchObject({ width: 190, height: 86 })
})

test('直向_外框貼齊推桿的寬度，拉寬後才對齊格線，拉回來就恢復', () => {
  const input = start([group('a', { count: 3 })], { direction: 'vertical' })
  expect(boxOf(input, 'a')).toMatchObject({ width: 304, height: 326 })
  const resize = (from: Input, width: number) => act(from, { kind: 'resize', id: 'a', width, height: 326 })
  expect(boxOf(resize(input, 370), 'a').width).toBe(390)
  expect(boxOf(resize(input, 9000), 'a').width).toBe(440)
  expect(boxOf(resize(resize(input, 370), 310), 'a').width).toBe(304)
})

test('折疊時縮放_不改變展開後的大小', () => {
  const input = fold(start(abcd()), 'a')
  const { width, height } = boxOf(input, 'a')
  const after = act(input, { kind: 'resize', id: 'a', width: width - 100, height })
  expect(boxOf(after, 'a').width).toBe(290)
  expect(boxOf(fold(after), 'a')).toMatchObject({ width: 390, height: 278 })
})

test('推桿變少_外框跟著縮小，恢復後回到使用者拉的大小', () => {
  const input = start([group('a')])
  const { width, height } = boxOf(input, 'a')
  const after = act(input, { kind: 'resize', id: 'a', width, height: height + 48 })
  const count = (number: number) => ({ ...after, groups: [group('a', { count: number, data: after.groups[0].data })] })
  expect(boxOf(count(1), 'a').height).toBe(132)
  expect(boxOf(count(4), 'a').height).toBe(326)
})

test('鍵盤移動與縮放_每次一格，擋到一個時互換先後', () => {
  const step = (dx: -1 | 0 | 1, dy: -1 | 0 | 1, resize = false): Action => ({ kind: 'step', id: 'd', dx, dy, resize })
  const input = start(abcd())
  expect(cells(act(input, step(1, 0))).d).toEqual([1, 6])
  expect(cells(act(input, step(0, -1)))).toEqual({ a: [0, 6], b: [4, 0], c: [8, 0], d: [0, 0] })
  // 再往下按就換回來，不會一直推著走
  expect(cells(act(act(input, step(0, -1)), step(0, 1)))).toEqual(cells(input))
  expect(boxOf(act(input, step(1, 0, true)), 'd').width).toBe(490)
  expect(grid.change!(input, step(-1, 0))).toEqual({})
})

test('單獨換方向_其他群組只在擋到時讓開，換回來就恢復', () => {
  const input = put(start([group('a', { count: 3 }), group('b'), group('c'), group('d')]), { d: [0, 6] })
  const turned = act(input, { kind: 'direction', id: 'a', direction: 'vertical' })
  expect(forms(turned)).toEqual({ a: 'strips', b: 'rows', c: 'rows', d: 'rows' })
  expect(cells(turned)).toEqual({ a: [0, 0], b: [4, 0], c: [8, 0], d: [0, 7] })
  expect(cells(act(turned, { kind: 'direction', id: 'a', direction: 'horizontal' }))).toEqual(cells(input))
})

test('直向與橫向_各記一份排列', () => {
  const horizontal = put(start(abcd()), { d: [6, 9] })
  const vertical = put(turned(horizontal, 'vertical'), { a: [3, 20] })
  expect(cells(vertical).a).toEqual([3, 20])
  expect(cells(turned(vertical, 'horizontal'))).toEqual(cells(horizontal))
  const again = act(vertical, { kind: 'action', key: 'reset' })
  expect(cells(again)).toEqual(cells(start(abcd(), { direction: 'vertical' })))
  expect(cells(turned(again, 'horizontal'))).toEqual(cells(horizontal))
})

test('新的群組_放進第一個放得下的空位，已排好的不動', () => {
  const input = put(start(abcd()), { b: [4, 20], d: [8, 6] })
  const before = cells(input)
  const more = { ...input, groups: [group('new'), ...input.groups, group('tall', { count: 14 })] }
  expect(cells(more)).toEqual({ ...before, new: [4, 0], tall: [0, 6] })
})

test('新的群組折疊著_空位放得下展開後的大小才放進去', () => {
  const input = put(start(abcd().slice(0, 3)), { a: [0, 3] })
  const added = (openForms: Group['forms']) => ({ ...input, groups: [...input.groups, { ...group('new', { folded: true }), openForms }] })
  // 上面空著 3 列；推桿一樣多，展開後的大小由主程式決定
  expect(cells(added(formsOf(1))).new).toEqual([0, 0])
  expect(cells(added(formsOf(2))).new).toEqual([4, 6])
})

test('隱藏的群組再出現_位置被佔用時放到空位，現在的不動', () => {
  const input = put(start(abcd()), { d: [0, 10] })
  const hidden = { ...input, groups: input.groups.slice(0, 3) }
  const moved = put(hidden, { a: [0, 10] })
  const back = { ...moved, groups: [...moved.groups, input.groups[3]] }
  expect(cells(back)).toEqual({ ...cells(moved), d: [0, 0] })
})

test('重新開始_隱藏的群組之後出現也不留在舊位置', () => {
  const input = put(start(abcd()), { d: [5, 30] })
  const reset = act({ ...input, groups: input.groups.slice(0, 3) }, { kind: 'action', key: 'reset' })
  expect(cells({ ...reset, groups: [...reset.groups, input.groups[3]] })).toEqual(cells(start(abcd())))
})

test('視窗變窄_往下排，放寬後恢復', () => {
  const input = put(start(abcd()), { b: [4, 8], d: [8, 6] })
  const narrow = (width: number) => ({ ...input, area: { width, height: 700 } })
  expect(cells(narrow(400))).toEqual({ a: [0, 0], c: [0, 6], d: [0, 12], b: [0, 18] })
  expect(boxOf(narrow(400), 'b').width).toBe(400)
  expect(cells(narrow(WIDE.width))).toEqual(cells(input))
})

test('視窗太窄時_說明不能移動與縮放的原因，換方向後放寬仍是原本的位置', () => {
  const input = { ...put(start([group('a'), group('b'), group('c', { count: 3 })]), { b: [4, 9] }), area: { width: 400, height: 700 } }
  const { locked, guides } = grid.arrange(input)
  expect([locked?.['zh-TW'], guides]).toEqual(['視窗太窄，暫時依序往下排', undefined])
  expect(Object.keys(locked!)).toEqual(expect.arrayContaining(['en', 'zh-CN', 'ja']))
  expect(grid.arrange({ ...input, area: WIDE })).not.toHaveProperty('locked')
  const turned = act(input, { kind: 'direction', id: 'c', direction: 'vertical' })
  expect(forms(turned).c).toBe('strips')
  expect(cells({ ...turned, area: WIDE })).toEqual({ a: [0, 0], b: [4, 9], c: [8, 0] })
})

test('看不懂的內容_當成沒有存過，缺少的部分補上', () => {
  const plain = cells(start(abcd()))
  const bad = ['x', 7, [], { version: 99 }, { version: 1, horizontal: { x: 'a', y: null } }, { version: 1, horizontal: [] }]
  for (const data of bad) {
    const groups = abcd().map((one) => ({ ...one, data: data as Group['data'] }))
    for (const shared of [null, 'x', [], { version: 1, turn: 'x', reset: 3 }] as Input['shared'][]) {
      expect(cells(start(groups, { shared })), JSON.stringify([data, shared])).toEqual(plain)
    }
  }
  const partial = { version: 1, horizontal: { x: 6.4, y: 9, sizes: { rows: [5], strips: 'x' } } }
  const input = start([group('a'), group('b', { data: partial })])
  expect(cells(input)).toEqual({ a: [0, 0], b: [6, 9] })
  expect(boxOf(input, 'b')).toMatchObject({ width: 490, height: 278 })
})

test('全部存在同一個位置_仍然分開放', () => {
  const same = { version: 1, horizontal: { x: 2, y: 3, w: 4, h: 6, turn: 1 } }
  const places = Object.values(cells(start(['a', 'b', 'c'].map((id) => group(id, { data: same })))))
  expect(new Set(places.map(String)).size).toBe(3)
  expect(places).toContainEqual([2, 3])
})
