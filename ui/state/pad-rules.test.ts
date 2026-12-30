import { expect, test } from 'vitest'
import { MASTERS, type Fn, type Item, type Problem, type Snapshot } from './api.ts'
import { FakeCore } from './fake/core.ts'
import { changeTo, commonUse, EMPTY, functionAt, moved, mustConfirm, optionUse, parseTarget, problemIn, replaceAt, targetKey } from './pad-rules.ts'
import { timeLeft } from './pad-texts.ts'

const set = (...items: Item[]): Fn => ({ type: 'set', until: 'stay', items })
const restart: Fn = { type: 'command', command: 'app/restart' }
const quiet = set({ faders: ['f1'], db: -20 })
const nested: Fn = { type: 'sequence', steps: [quiet, { type: 'choose', choices: [{ name: 'a', function: quiet }, { name: 'b', function: restart }] }] }

test('換掉裡面的功能_只改那一個，其他與名稱不變', () => {
  const next = replaceAt(nested, [1, 1], quiet)
  expect(functionAt(next, [1, 1])).toBe(quiet)
  expect(next).toEqual({ type: 'sequence', steps: [quiet, { type: 'choose', choices: [{ name: 'a', function: quiet }, { name: 'b', function: quiet }] }] })
  expect(functionAt(nested, [1, 5])).toBeUndefined()
})

test('一定要確認_有風險的內容或裡面要確認時；開啟選單時還沒執行裡面的', () => {
  const data = {
    commands: { 'app/restart': { risky: true } },
    options: { 'app/rate': { risky: true } },
  } as unknown as Pick<Snapshot, 'commands' | 'options'>
  const steps = (...inside: Fn[]): Fn => ({ type: 'sequence', steps: inside })
  const choose = (next: boolean): Fn => ({ type: 'choose', next, choices: [{ name: '', function: restart }] })
  const cases = [
    restart,
    set({ option: 'app/rate', item: 'x' }),
    steps(quiet, restart),
    steps({ ...quiet, confirm: true }),
    choose(true),
    choose(false),
    { ...quiet, confirm: true },
  ]
  expect(cases.map((fn) => mustConfirm(fn, data))).toEqual(['risky', 'risky', 'risky', 'inside', 'risky', null, null])
})

test('一步裡的問題_放錯位置比找不到對象先說明', () => {
  const problems: Problem[] = [
    { at: [1, 0], item: 0, reason: 'missing' },
    { at: [1, 1], item: null, reason: 'hold' },
    { at: [10], item: null, reason: 'menu' },
  ]
  expect([[0], [1], [1, 0], [10]].map((path) => problemIn(problems, path))).toEqual([null, 'hold', 'missing', 'menu'])
})

test('對象_轉成選單的值後可以還原', () => {
  const targets = [{ kind: MASTERS }, { kind: 'app/mic:1' }, { faders: ['f1'] }, { faders: ['f1', 'f2'] }]
  expect(targets.map((one) => parseTarget(targetKey(one)))).toEqual(targets)
})

test('更換功能_原本的內容放進依序執行與從幾個裡選一個，沒有內容時不留下空的一步', () => {
  const sequence: Fn = { type: 'sequence', steps: [quiet, { type: 'wait', seconds: 60 }] }
  const choose: Fn = { type: 'choose', choices: [{ name: 'x', function: quiet }] }
  expect(changeTo(restart, sequence, ['1', '2'])).toEqual({ type: 'sequence', steps: [restart] })
  expect(changeTo(quiet, choose, ['1', '2'])).toEqual({ type: 'choose', choices: [{ name: '1', function: quiet }, { name: '2', function: EMPTY }] })
  expect(changeTo(EMPTY, sequence, ['1', '2'])).toBe(sequence)
  expect(changeTo(choose, sequence, ['1', '2'])).toBe(sequence)
})

test('常見的用途_帶入目前輸出的推桿；沒有任何推桿時是空的，不會送出不完整的內容', async () => {
  const data = await new FakeCore(['zh-TW']).request('state.get', {})
  const names = ['日常', '會議', '夜間'] as const
  expect(commonUse('mute', data, 'phone', names)).toEqual({ type: 'set', until: 'press', items: [{ kind: 'sys', mute: true }] })
  expect(commonUse('volume', data, 'phone', names)).toEqual({ type: 'set', until: 'stay', items: [{ faders: ['phone'], db: -20 }] })
  const none = { ...data, faders: {}, groups: {} }
  expect(commonUse('several', none, null, names)).toEqual({ type: 'set', until: 'press', items: [] })
})

test('插件的選項做成從幾個裡選一個_帶入全部可以用的項目', () => {
  const items = Array.from({ length: 10 }, (_, index) => ({ id: `i${index}`, name: `項目 ${index}`, hidden: index === 3 }))
  const fn = optionUse({ id: 'app/effect', items } as never, ({ name }) => name as string)
  expect(fn.type === 'choose' && fn.choices.length).toBe(9)
  expect(fn).toHaveProperty('choices.8', { name: '項目 9', function: set({ option: 'app/effect', item: 'i9' }) })
})

test('移動一項_往上與往下', () => {
  expect([moved(['a', 'b', 'c'], 2, 1), moved(['a', 'b', 'c'], 0, 1)]).toEqual([['a', 'c', 'b'], ['b', 'a', 'c']])
})

test('還剩多久_不到一秒仍算一秒，超過一小時才寫小時', () => {
  expect([1, 61_000, 1_800_000, 3_723_000, -5].map(timeLeft)).toEqual(['0:01', '1:01', '30:00', '1:02:03', '0:00'])
})
