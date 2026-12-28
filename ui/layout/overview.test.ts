import { expect, test } from 'vitest'
import { extraRowHeight } from './overview.ts'

test.each([
  ['平分剩下的空間', 90, 5, 18],
  ['空間很多時有上限', 900, 5, 28],
  ['空間不足', -40, 5, 0],
  ['沒有推桿', 100, 0, 0],
])('單一輸出橫向%s_每列增加的高度正確', (_case, free, rows, extra) => {
  expect(extraRowHeight(free, rows)).toBe(extra)
})
