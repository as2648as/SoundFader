import { expect, test } from 'vitest'
import type { Change, Fader, Input, LayoutPlugin, Result, SelectInput, Sizes } from '../layout-plugins/api.ts'
import { barSize } from '../style-plugins/kit/bar-size.ts'
import { nearest, optionsOf, prepare, runArrange, runChange, runLook, runSelect, settle, shownOptions } from './arranging.ts'
import type { StripSize } from './group-size.ts'

const sizes: Sizes = {
  min: { width: 100, height: 80 },
  natural: { width: 200, height: 100 },
  max: { width: 400, height: 300 },
}
const group = (id: string) => ({ id, folded: false, foldable: true, faders: [], shown: [], forms: { strips: sizes, rows: sizes }, data: null })
const input: Input = {
  area: { width: 500, height: 300 },
  gap: 10,
  options: {},
  groups: [group('a'), group('b')],
  shared: null,
  pads: null,
}
const box = (x: number, y = 0, change = {}) => ({ x, y, width: 200, height: 100, form: 'strips' as const, ...change })
const plugin = (result: unknown, change?: unknown): LayoutPlugin => ({
  api: 1,
  id: 'test',
  name: { en: 'Test' },
  icon: '',
  arrange: () => result as Result,
  change: () => change as Change,
})
const good = { height: 100, boxes: { a: box(0), b: box(210) } }

test('正確的結果_照著使用', () => {
  expect(runArrange(plugin(good), input)).toEqual(good)
})

test.each<[string, object, RegExp]>([
  ['少了群組', { boxes: { a: box(0) } }, /數量/],
  ['多了不認得的群組', { boxes: { a: box(0), c: box(210) } }, /少了 b/],
  ['重疊', { boxes: { a: box(0), b: box(150) } }, /重疊/],
  ['超出右邊', { boxes: { a: box(0), b: box(310) } }, /超出區域/],
  ['超出左邊', { boxes: { a: box(-5), b: box(210) } }, /超出區域/],
  ['比最小的還小', { boxes: { a: box(0, 0, { width: 90 }), b: box(210) } }, /太小/],
  ['不是數字', { boxes: { a: box(NaN), b: box(210) } }, /不是數字/],
  ['不能用的呈現方式', { boxes: { a: box(0, 0, { form: 'line' }), b: box(210) } }, /不能用 line/],
  ['整體高度太小', { height: 90 }, /整體高度/],
  ['整體高度不是數字', { height: Infinity }, /整體高度/],
  ['不能移動的原因沒有英文', { locked: { 'zh-TW': '太窄' } }, /locked .*英文/],
  ['不能移動的原因不是文字', { locked: true }, /locked .*英文/],
])('排法的結果%s_不使用', (_case, change, reason) => {
  expect(() => runArrange(plugin({ ...good, ...change }), input)).toThrow(reason)
})

const zone = (id: string, change = {}) => ({ id, title: { en: id }, x: 0, y: 0, width: 200, height: 128, ...change })
const apart = { height: 270, boxes: { a: box(0, 28), b: box(0, 170) } }

test('分區_群組在標題下面或完全在外面，可以使用', () => {
  const result = { ...apart, sections: [zone('live'), zone('game', { x: 210 })] }
  expect(runArrange(plugin(result), input)).toEqual(result)
})

test.each<[string, unknown, RegExp]>([
  ['群組蓋到標題', [zone('live', { y: 5 })], /a 蓋到區塊 live/],
  ['群組只有一部分在裡面', [zone('live', { width: 100 })], /a 蓋到區塊 live/],
  ['區塊重疊', [zone('live'), zone('game', { y: 120, height: 150 })], /game 和 live 重疊/],
  ['識別碼重複', [zone('live'), zone('live', { x: 210 })], /重複/],
  ['沒有標題', [zone('live', { title: 'Live' })], /英文/],
  ['超出右邊', [zone('live', { width: 501 })], /超出區域/],
  ['超出整體高度', [zone('live', { height: 271 })], /超出整體高度/],
  ['放不下標題', [zone('live', { x: 210, height: 20 })], /放不下標題/],
  ['不是數字', [zone('live', { x: NaN })], /不是數字/],
  ['不是陣列', {}, /陣列/],
])('分區%s_不使用', (_case, sections, reason) => {
  expect(() => runArrange(plugin({ ...apart, sections }), input)).toThrow(reason)
})

const copied = { ...input, groups: input.groups.map((one) => ({ ...one, foldedForms: { rows: sizes, line: sizes } })) }
const withCopy = (copies: unknown) => plugin({ height: 270, boxes: good.boxes, copies })

test('展開的群組另外放一份折疊後的樣子_沒有重疊時可以使用，量出高度後沿用第一次的寬度', () => {
  const copy = box(0, 110, { form: 'line' })
  expect(runArrange(withCopy({ a: copy }), copied).copies).toEqual({ a: copy })
  const first = runArrange(withCopy({ a: copy }), copied)
  expect(settle(withCopy({ a: { ...copy, width: 150, height: 120, form: 'rows' } }), copied, first).copies).toEqual({ a: { ...copy, height: 120 } })
  expect(() => settle(withCopy({}), copied, first)).toThrow(/同一批/)
})

test.each<[string, unknown, RegExp]>([
  ['和群組重疊', { a: box(0, 50, { form: 'line' }) }, /a 的副本 和 a 重疊/],
  ['彼此重疊', { a: box(0, 110, { form: 'line' }), b: box(150, 110, { form: 'line' }) }, /b 的副本 和 a 的副本 重疊/],
  ['太小', { a: box(0, 110, { form: 'line', width: 90 }) }, /a 的副本 太小/],
  ['超出整體高度', { a: box(0, 200, { form: 'line' }) }, /a 的副本 超出整體高度/],
  ['用了沒有的呈現方式', { a: box(0, 110) }, /a 的副本 不能用 strips/],
  ['沒有這個群組', { c: box(0, 110, { form: 'line' }) }, /不能有 c/],
])('折疊後的樣子%s_不使用', (_case, copies, reason) => {
  expect(() => runArrange(withCopy(copies), copied)).toThrow(reason)
})

test('已經折疊的群組_不能再放一份', () => {
  const groups = [{ ...input.groups[0], folded: true }, input.groups[1]]
  expect(() => runArrange(withCopy({ a: box(0, 110, { form: 'line' }) }), { ...input, groups })).toThrow(/不能有 a/)
})

const note = (change = {}) => ({ text: { en: 'Pick a group' }, x: 210, y: 0, width: 290, height: 170, ...change })
const noted = { ...apart, sections: [zone('live')] }

test('說明_在群組與區塊以外的地方，可以使用', () => {
  const result = { ...noted, note: note() }
  expect(runArrange(plugin(result), input)).toEqual(result)
})

test.each<[string, unknown, RegExp]>([
  ['沒有英文', note({ text: { 'zh-TW': '點群組' } }), /英文/],
  ['是 null', null, /英文/],
  ['不是數字', note({ y: NaN }), /不是數字/],
  ['沒有高度', note({ height: 0 }), /大於 0/],
  ['寬度是負的', note({ width: -10 }), /大於 0/],
  ['超出左邊', note({ x: -5, y: 130, width: 40, height: 30 }), /超出區域/],
  ['超出上面', note({ y: -5 }), /超出區域/],
  ['超出右邊', note({ width: 291 }), /超出區域/],
  ['超出整體高度', note({ height: 271 }), /超出整體高度/],
  ['和群組重疊', note({ x: 190, y: 160, height: 100 }), /note 和 b 重疊/],
  ['和區塊重疊', note({ x: 0, width: 100, height: 20 }), /note 和區塊 live 重疊/],
])('說明%s_不使用', (_case, wrong, reason) => {
  expect(() => runArrange(plugin({ ...noted, note: wrong }), input)).toThrow(reason)
})

test('折疊的群組_附上展開並顯示全部推桿時的大小；沒有折疊的不附', () => {
  const faders = ['x', 'y', 'm'].map((id) => ({ id, master: id === 'm' }) as Fader)
  const groups = [true, false].map((folded) => ({ id: folded ? 'shut' : 'open', folded, foldable: true, faders, data: null }))
  const strip: StripSize = (situation) => barSize({ ...situation, master: false, iconOnly: false })
  const master: StripSize = (situation) => barSize({ ...situation, master: true, iconOnly: false })
  const { input: prepared } = prepare(plugin(good), { ...input, groups }, (_id, _picked, folded) => ({
    strips: folded ? [master] : [strip, strip, master],
    masterOnly: folded,
    fixed: { vertical: null, horizontal: null },
  }))
  const [shut, open] = prepared.groups
  expect(shut.forms.strips!.natural.width).toBe(142)
  expect(shut.openForms).toEqual(open.forms)
  // 18 + 90 × 2 + 106
  expect(open.forms.strips!.natural.width).toBe(304)
  expect(open).not.toHaveProperty('openForms')
  // 展開的群組則附上折疊後的大小
  expect(open.foldedForms).toEqual(shut.forms)
  expect(shut).not.toHaveProperty('foldedForms')
})

test('挑選推桿_不正確的群組用預設的並列出原因，其他群組照用', () => {
  const faders = ['x', 'y'].map((id) => ({ id }) as Fader)
  const groups = ['a', 'b', 'c', 'd', 'e'].map((id) => ({ id, folded: false, foldable: true, faders, data: null }))
  const input: SelectInput = { options: {}, shared: null, groups }
  const run = (select: () => unknown) => runSelect({ ...plugin(good), select: select as LayoutPlugin['select'] }, input)
  const { picked, problems } = run(() => ({ a: ['y', 'x'], b: [], c: ['x', 'x'], d: ['z'], e: 'x', f: ['x'] }))
  expect(picked).toEqual({ a: ['y', 'x'] })
  expect(problems).toEqual(['b 至少要顯示一支推桿', 'c 的推桿重複', 'd 沒有推桿 z', 'e 至少要顯示一支推桿', '沒有 f'])
  const thrown = run(() => {
    throw new Error('壞掉')
  })
  expect(thrown).toEqual({ picked: {}, problems: ['Error: 壞掉'] })
  expect(run(() => null).problems).toHaveLength(1)
})

test('區域比最小的還窄_可以縮到區域的寬度', () => {
  const narrow = { ...input, area: { width: 60, height: 300 }, groups: [group('a')] }
  const result = { height: 100, boxes: { a: box(0, 0, { width: 60 }) } }
  expect(runArrange(plugin(result), narrow)).toEqual(result)
})

test('量出高度後寬度改變_沿用第一次的寬度，重疊時不使用', () => {
  const moved = (x: number) => ({ height: 100, boxes: { a: box(0, 0, { width: 150, form: 'rows' }), b: box(x) } })
  expect(settle(plugin(moved(210)), input, good)).toEqual(good)
  expect(() => settle(plugin(moved(160)), input, good)).toThrow(/重疊/)
})

test.each<[string, unknown, RegExp]>([
  ['順序少了群組', { order: ['a'] }, /同一批/],
  ['順序重複', { order: ['a', 'a'] }, /同一批/],
  ['改到別的群組', { data: { c: 1 } }, /沒有 c/],
  ['內容太大', { data: { a: '字'.repeat(700) } }, /2 KB/],
  ['沒有宣告就折疊群組', { folded: { a: true } }, /edit.toggle/],
  ['共用的內容太大', { shared: '字'.repeat(5500) }, /16 KB/],
])('編輯的結果%s_不使用', (_case, change, reason) => {
  expect(() => runChange(plugin(good, change), input, { kind: 'action', key: 'reset' })).toThrow(reason)
})

test('自行處理折疊_只能改看得到的群組，要是開或關；不能折疊的略過', () => {
  const run = (folded: unknown) =>
    runChange({ ...plugin(good, { folded }), edit: { toggle: true } }, input, { kind: 'toggle', id: 'a' })
  expect(run({ a: true, b: false })).toHaveProperty('folded', { a: true, b: false })
  const [a, b] = input.groups
  const fixed = { ...input, groups: [{ ...a, foldable: false }, b] }
  const change = (folded: object) => runChange({ ...plugin(good, { folded }), edit: { toggle: true } }, fixed, { kind: 'action', key: 'reset' })
  expect(change({ a: false, b: true })).toHaveProperty('folded', { b: true })
  expect(change({ a: false })).not.toHaveProperty('folded')
  expect(() => run({ c: true })).toThrow(/沒有 c/)
  expect(() => run({ a: 1 })).toThrow(/true 或 false/)
})

test('共用的內容_沒有給、清掉與改變分得出來', () => {
  const shared = (change: unknown) => runChange(plugin(good, change), input, { kind: 'action', key: 'reset' })
  expect('shared' in shared({ data: { a: 1 }, shared: undefined })).toBe(false)
  expect(shared({ shared: null })).toHaveProperty('shared', null)
  expect(shared({ shared: { zones: 2 } })).toHaveProperty('shared', { zones: 2 })
})

test('數字_換成範圍內最接近而且對齊間隔的值', () => {
  const [gain, port] = [{ min: -0.3, max: 0.6, step: 0.1 }, { min: 1, max: 9 }]
  expect([0.26, 9, -9].map((wanted) => nearest(gain, wanted))).toEqual([0.3, 0.6, -0.3])
  expect([3.4, 0, 99].map((wanted) => nearest(port, wanted))).toEqual([3, 1, 9])
  // 上限沒有對齊時，停在最後一格
  expect(nearest({ min: 0, max: 10, step: 4 }, 10)).toBe(8)
})

test('存檔的選項不認得或超出範圍_改用預設值', () => {
  const name = { en: '' }
  const items = [{ id: 'x', name }, { id: 'y', name }]
  const layout: LayoutPlugin = {
    ...plugin(good),
    options: [
      { id: 'choice', name, type: 'choice', items, default: 'x' },
      { id: 'toggle', name, type: 'switch', default: true },
      { id: 'number', name, type: 'number', min: 1, max: 5, step: 1, default: 2 },
      { id: 'height', name, type: 'number', min: 1, max: 5, step: 1, default: 3, auto: name },
      { id: 'title', name, type: 'text', default: 'a', maxLength: 3 },
    ],
  }
  const defaults = { choice: 'x', toggle: true, number: 2, height: 3, title: 'a' }
  expect(optionsOf(layout)).toEqual(defaults)
  // 只有宣告了 auto 的數字可以是自動
  expect(optionsOf(layout, { choice: 'z', toggle: 'no', number: 'auto', height: 9, title: '四個字啊', other: 1 })).toEqual(defaults)
  const saved = { choice: 'y', toggle: false, number: 4, height: 'auto', title: '三個字' }
  expect(optionsOf(layout, saved)).toEqual(saved)
})

const padded = { height: 270, boxes: { a: box(0), b: box(210) } }
const needed = { ...input, pads: { width: 300, height: 120 } }
const pads = (change = {}) => ({ x: 0, y: 110, width: 500, height: 120, ...change })

test('按鈕區_放得下而且沒有重疊，可以使用；沒有按鈕時不檢查', () => {
  const result = { ...padded, pads: pads() }
  expect(runArrange(plugin(result), needed)).toEqual(result)
  const anywhere = { ...padded, pads: pads({ y: 0, height: 0 }) }
  expect(runArrange(plugin(anywhere), input)).toEqual(anywhere)
})

test.each<[string, unknown, RegExp]>([
  ['不是數字', pads({ y: NaN }), /不是數字/],
  ['太窄', pads({ width: 299 }), /pads 太小/],
  ['太矮', pads({ height: 119 }), /pads 太小/],
  ['超出右邊', pads({ x: 1 }), /pads 超出區域/],
  ['超出整體高度', pads({ y: 160 }), /pads 超出整體高度/],
  ['和群組重疊', pads({ y: 90 }), /重疊/],
])('按鈕區%s_不使用', (_case, wrong, reason) => {
  expect(() => runArrange(plugin({ ...padded, pads: wrong }), needed)).toThrow(reason)
})

test('推桿怎麼畫_沒寫的用預設；不正確或拋出錯誤時全部用預設並說明原因', () => {
  const usual = { form: 'rows', align: 'center', faderHeight: null }
  const run = (look?: () => unknown) => runLook({ ...plugin(good), ...(look && { look: look as LayoutPlugin['look'] }) }, {})
  expect(run()).toEqual({ look: usual, problem: null })
  expect(run(() => ({ form: 'strips', faderHeight: 200 }))).toEqual({ look: { form: 'strips', align: 'center', faderHeight: 200 }, problem: null })
  for (const wrong of [null, { form: 'line' }, { align: 'top' }, { form: 'strips', faderHeight: 0 }, { faderHeight: NaN }]) {
    const { look, problem } = run(() => wrong)
    expect([look, typeof problem]).toEqual([usual, 'string'])
  }
  expect(run(() => { throw new Error('壞掉') }).problem).toContain('壞掉')
})

test('只在某個選項是某個值時才有用的選項_其他時候不列出', () => {
  const name = { en: '' }
  const options: LayoutPlugin['options'] = [
    { id: 'on', name, type: 'switch', default: false },
    { id: 'size', name, type: 'number', min: 1, max: 5, step: 1, default: 2, when: { on: true } },
  ]
  const keys = (on: boolean) => shownOptions(options, { on, size: 2 }).map(({ id }) => id)
  expect([keys(false), keys(true)]).toEqual([['on'], ['on', 'size']])
})
