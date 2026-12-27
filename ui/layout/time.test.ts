import { expect, test } from 'vitest'
import { shortTime } from './time.ts'

const at = (year: number, month: number, day: number, hour = 9, minute = 5) =>
  new Date(year, month - 1, day, hour, minute).getTime()
const now = at(2026, 12, 28, 10, 0)

test.each([
  ['今天', at(2026, 12, 28), '09:05'],
  ['昨天深夜', at(2026, 12, 27, 23, 59), '昨天 23:59'],
  ['3 天前', at(2026, 12, 25), '3 天前 09:05'],
  ['超過一週', at(2026, 12, 21), '12/21 09:05'],
  ['去年', at(2025, 12, 28), '2025/12/28 09:05'],
])('%s的訊息_精簡顯示時間', (_case, time, text) => {
  expect(shortTime(time, now, 'zh-Hant', 'h23')).toBe(text)
})

test('切換介面語言_舊訊息的時間跟著換', () => {
  expect(shortTime(at(2026, 12, 27, 21), now, 'en', 'h12')).toBe('yesterday 9:05 PM')
})
