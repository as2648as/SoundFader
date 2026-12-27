import { expect, test } from 'vitest'
import { arrange, moveItem, rearrange, type Sortable } from './order.ts'

const item = (id: string, lockedSlot: number | null = null): Sortable => ({ id, lockedSlot })
const ids = (items: Sortable[]) => items.map((i) => i.id).join('')

test('有鎖定的推桿_固定在自己的格子', () => {
  expect(ids(arrange([item('a'), item('b'), item('x', 0), item('c')]))).toBe('xabc')
})

test('鎖定的格子超過推桿數量_排在最後', () => {
  expect(ids(arrange([item('x', 9), item('a'), item('b')]))).toBe('abx')
})

test('推桿移過鎖定的推桿_繞過它', () => {
  const items = [item('a'), item('x', 1), item('b'), item('c')]
  expect(ids(moveItem(items, 'a', null))).toBe('bxca')
})

test('移動鎖定的推桿_順序不變', () => {
  expect(ids(moveItem([item('a'), item('x', 1), item('b')], 'x', null))).toBe('axb')
})

test('只調整其中一段_其他項目留在原位', () => {
  expect(rearrange(['a', 'x', 'b', 'y', 'c'], ['c', 'a', 'b'])).toEqual(['c', 'x', 'a', 'y', 'b'])
})
