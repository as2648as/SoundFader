import { expect, test } from 'vitest'
import { clampDb, dbAt, formatDb, parseDb, positionOf, tickBackground } from './fader.ts'

test.each([
  [0, 0.75],
  [-30, 0.23],
  [-Infinity, 0],
])('音量 %s dB_對應推桿位置 %s', (db, position) => {
  expect(positionOf(db)).toBeCloseTo(position, 10)
})

test('推桿拖到任一位置_換回的音量和位置一致', () => {
  for (const position of [0, 0.05, 0.12, 0.4, 0.75, 0.9, 1]) {
    expect(positionOf(dbAt(position))).toBeCloseTo(position, 10)
  }
})

test('推桿拖出範圍_停在上下限', () => {
  expect([dbAt(-0.5), dbAt(1.5)]).toEqual([-60, 12])
})

test.each([
  ['超過上限', 20, 12, 12],
  ['軟體限制為 0 dB', 3, 0, 0],
  ['低於下限', -80, 12, -Infinity],
  ['有多餘的小數', -6.04, 12, -6],
])('設定的音量%s_套用後得到可用的值', (_case, db, max, expected) => {
  expect(clampDb(db, max)).toBe(expected)
})

test.each([
  [-60, '-∞'],
  [-6, '-6.0'],
  [0, '0.0'],
  [3, '+3.0'],
])('音量 %s_顯示為 %s', (db, text) => {
  expect(formatDb(db)).toBe(text)
})

test.each([
  ['+3.5 dB', 3.5],
  ['−１２', -12],
  ['-6,5', -6.5],
  ['-∞', -Infinity],
  ['-inf', -Infinity],
  ['abc', null],
  ['1-2', null],
])('輸入音量「%s」_讀成 %s', (text, db) => {
  expect(parseDb(text)).toBe(db)
})

test('刻度_依推桿曲線放在對應位置', () => {
  // -6 dB 在 0.612，直向由上往下算是 38.80%
  expect(tickBackground(false)).toContain('0 38.80% / 100% 1px')
  expect(tickBackground(true)).toContain('61.20% 0 / 1px 100%')
})
