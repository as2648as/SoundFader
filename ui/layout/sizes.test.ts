import { expect, test } from 'vitest'
import { padRowHeight } from './sizes.ts'

test.each([
  ['放得下_照設定', 100, 2, 800, 100],
  ['放不下_縮到剩下的空間', 100, 2, 500, 81],
  ['再小也不會比預設矮', 100, 4, 300, 42],
  ['沒有按鈕時當成一列', 120, 0, 430, 100],
])('按鈕每一列的高度_%s', (_case, wanted, rows, height, expected) => {
  expect(padRowHeight(wanted, rows, height)).toBe(expected)
})
