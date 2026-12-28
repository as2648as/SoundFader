import { expect, test } from 'vitest'
import { extraRowHeight } from './overview.ts'

test.each([
  ['兩排卡片', 90, [{ top: 0, rows: 5 }, { top: 0, rows: 3 }, { top: 200, rows: 4 }], false, 10],
  ['空間很多的總覽', 900, [{ top: 0, rows: 5 }], false, 16],
  ['空間很多的單一輸出', 900, [{ top: 0, rows: 5 }], true, 28],
  ['空間不足', -40, [{ top: 0, rows: 5 }], false, 0],
  ['沒有推桿', 100, [], false, 0],
])('橫向%s_每列增加的高度正確', (_case, free, groups, single, extra) => {
  expect(extraRowHeight(free, groups, single)).toBe(extra)
})
