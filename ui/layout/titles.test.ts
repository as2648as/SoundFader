import { expect, test } from 'vitest'
import { showIconsOnly, titleColumnWidth } from './titles.ts'

const text = (textWidth: number) => ({ hasIcon: false, textWidth })

test('橫向名稱欄_依最長的名稱決定寬度', () => {
  expect(titleColumnWidth([text(42), text(58)], false)).toBe(59)
})

test.each([
  ['總覽只有文字', false, false, 70],
  ['單一輸出只有文字', true, false, 96],
  ['單一輸出有圖示', true, true, 119],
])('%s且名稱很長_停在上限', (_case, single, hasIcon, width) => {
  expect(titleColumnWidth([{ hasIcon, textWidth: 300 }], single)).toBe(width)
})

test('名稱有圖示_寬度包含圖示與間距', () => {
  expect(titleColumnWidth([{ hasIcon: true, textWidth: 40 }], false)).toBe(64)
})

test.each([
  ['窄推桿的名稱被截斷', 70, true, true],
  ['窄推桿的名稱放得下', 70, false, false],
  ['寬推桿的名稱被截斷', 108, true, false],
])('直向%s_是否只留圖示：%s', (_case, width, truncated, expected) => {
  const strips = [
    { width: 108, truncated: false },
    { width, truncated },
  ]
  expect(showIconsOnly({ layout: 'strips', strips })).toBe(expected)
})

test.each([
  ['單行推桿太短', true, 109, 400, false, true],
  ['單行推桿夠長但名稱被截斷', true, 110, 400, true, false],
  ['兩行排列、很窄且名稱被截斷', false, 90, 199, true, true],
  ['兩行排列、夠寬', false, 90, 200, true, false],
  ['拖曳的行程和寬度無關', true, Infinity, 400, true, false],
  ['拖曳的行程和寬度無關、很窄且名稱被截斷', true, Infinity, 199, true, true],
])('橫向%s_是否只留圖示正確', (_case, oneLine, faderWidth, rowWidth, truncated, expected) => {
  expect(showIconsOnly({ layout: 'rows', oneLine, faderWidth, rowWidth, truncated })).toBe(expected)
})
test('同群組有重複圖示_名稱保留文字', () => {
  expect(showIconsOnly({ layout: 'rows', oneLine: true, faderWidth: 80, rowWidth: 300, truncated: true }, ['speaker', 'speaker'])).toBe(false)
})
test('直向同群組有重複圖示_名稱保留文字', () => {
  expect(showIconsOnly({ layout: 'strips', strips: [{ width: 60, truncated: true }] }, ['speaker', 'speaker'])).toBe(false)
})

test('同群組圖示各不相同_保留只顯示圖示的排法', () => {
  expect(showIconsOnly({ layout: 'rows', oneLine: true, faderWidth: 80, rowWidth: 300, truncated: true }, ['speaker', 'app-a'])).toBe(true)
})

test('橫向預設通用圖示_不取代單推桿名稱', () => {
  expect(
    showIconsOnly({ layout: 'rows', oneLine: true, faderWidth: 80, rowWidth: 100, truncated: true }, ['volume-high'], true),
  ).toBe(false)
})

test('直向預設通用圖示_不取代單推桿名稱', () => {
  expect(showIconsOnly({ layout: 'strips', strips: [{ width: 60, truncated: true }] }, ['volume-high'], true)).toBe(false)
})

test('程式圖示與自選圖示_仍可自動隱藏名稱', () => {
  expect(showIconsOnly({ layout: 'rows', oneLine: true, faderWidth: 80, rowWidth: 100, truncated: true }, ['app:steam'])).toBe(true)
  expect(showIconsOnly({ layout: 'strips', strips: [{ width: 60, truncated: true }] }, ['builtin:headphones'])).toBe(true)
})
