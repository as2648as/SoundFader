import { expect, test } from 'vitest'
import { clampDb, formatDb, parseDb, Scale } from './fader.ts'

const usual = new Scale(12)

test.each([
  [0, 0.75],
  [-30, 0.23],
  [-Infinity, 0],
  [12, 1],
])('音量 %s dB_對應推桿位置 %s', (db, position) => {
  expect(usual.positionOf(db)).toBeCloseTo(position, 10)
})

test.each([
  ['最高的是 0 dB_仍然到 +12', 0, 12, 0.75, 0.41],
  ['最高的是 +24', 24, 24, 0.667, 0.364],
  ['最高的是 +48', 48, 48, 0.6, 0.328],
])('刻度頂端_%s，常用範圍仍然夠長', (_case, highest, top, zero, used) => {
  const scale = new Scale(highest)
  expect(scale.top).toBe(top)
  expect(scale.positionOf(0)).toBeCloseTo(zero, 3)
  expect(scale.positionOf(0) - scale.positionOf(-20)).toBeCloseTo(used, 3)
})

test('推桿拖到任一位置_換回的音量和位置一致', () => {
  for (const top of [12, 13.5, 24, 48]) {
    const scale = new Scale(top)
    for (const position of [0, 0.05, 0.12, 0.4, 0.75, 0.9, 1]) {
      expect(scale.positionOf(scale.dbAt(position))).toBeCloseTo(position, 10)
    }
    expect([scale.dbAt(-0.5), scale.dbAt(1.5)]).toEqual([-60, top])
  }
})

test.each([
  ['一般的高度', 12, 300, [6, 12, -6, -12, -18, -36, -48]],
  ['很矮_只留幾條', 12, 100, [12, -12, -48]],
  ['頂端是 +48', 48, 300, [6, 12, 24, 48, -6, -12, -18, -36]],
])('刻度_%s，相鄰的不會太擠', (_case, top, length, expected) => {
  const scale = new Scale(top)
  const ticks = scale.ticks(length)
  expect(ticks).toEqual(expected)
  const places = [0, ...ticks].map((db) => scale.positionOf(db) * length).sort((a, b) => a - b)
  for (let i = 1; i < places.length; i++) expect(places[i] - places[i - 1]).toBeGreaterThanOrEqual(24)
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
