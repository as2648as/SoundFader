import { expect, test } from 'vitest'
import { cardWidth, extraRowHeight } from './overview.ts'

const strip = (iconOnly = false) => ({ isMaster: false, iconOnly })
const master = { isMaster: true, iconOnly: false }

test('直向總覽_卡片寬度依推桿最多的群組', () => {
  // 18 + (6 + 84) × 2 + (6 + 100)
  expect(cardWidth([[strip(), master], [strip(), strip(), master]], 'vertical')).toBe(304)
})

test('推桿只顯示圖示_卡片較窄', () => {
  expect(cardWidth([[strip(true), master]], 'vertical')).toBe(206)
})

test('沒有展開的群組_直向也用橫向卡片的寬度', () => {
  expect(cardWidth([], 'vertical')).toBe(290)
})

test('橫向總覽_卡片固定最小寬度', () => {
  expect(cardWidth([[strip(), master]], 'horizontal')).toBe(290)
})

test.each([
  ['兩排卡片', 90, [{ top: 0, rows: 5 }, { top: 0, rows: 3 }, { top: 200, rows: 4 }], false, 10],
  ['空間很多的總覽', 900, [{ top: 0, rows: 5 }], false, 16],
  ['空間很多的單一輸出', 900, [{ top: 0, rows: 5 }], true, 28],
  ['空間不足', -40, [{ top: 0, rows: 5 }], false, 0],
  ['沒有推桿', 100, [], false, 0],
])('橫向%s_每列增加的高度正確', (_case, free, groups, single, extra) => {
  expect(extraRowHeight(free, groups, single)).toBe(extra)
})
