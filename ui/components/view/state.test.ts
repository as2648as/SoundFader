import { expect, test } from 'vitest'
import { reuse } from './state.ts'

test('只有一部分改變_沒有改變的部分是原本的物件', () => {
  const before = { groups: [{ id: 'a', faders: ['x'] }], faders: { x: { db: -Infinity }, y: { db: -6 } } }
  const next = reuse(before, { groups: [{ id: 'a', faders: ['x'] }], faders: { x: { db: -Infinity }, y: { db: -5 } } })
  expect(next).toEqual({ groups: [{ id: 'a', faders: ['x'] }], faders: { x: { db: -Infinity }, y: { db: -5 } } })
  expect([next.groups === before.groups, next.faders.x === before.faders.x, next.faders === before.faders]).toEqual([true, true, false])
  expect(before.faders.y.db).toBe(-6)
})

test('內容完全相同_整份都是原本的物件', () => {
  const before = { data: null, list: [1, { a: undefined }] }
  expect(reuse(before, { data: null, list: [1, { a: undefined }] })).toBe(before)
})

test.each<[string, unknown, unknown]>([
  ['陣列變短', [1, 2], [1]],
  ['陣列變長', [1], [1, 2]],
  ['陣列換順序', ['a', 'b'], ['b', 'a']],
  ['少了欄位', { a: 1, b: 2 }, { a: 1 }],
  ['多了欄位', { a: 1 }, { a: 1, b: 2 }],
  ['欄位從沒有寫改成 undefined', { a: 1 }, { b: undefined }],
  ['物件換成陣列', {}, []],
  ['有內容換成 null', { a: 1 }, null],
])('%s_使用新的內容', (_, before, next) => {
  const result = reuse(before, next)
  expect(result).not.toBe(before)
  expect(result).toStrictEqual(next)
})
