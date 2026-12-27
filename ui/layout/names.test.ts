import { expect, test } from 'vitest'
import { shortName, shortNames } from './names.ts'

test.each([
  ['喇叭 (Realtek(R) Audio)', '喇叭'],
  ['Line 1 (USB Audio Device)', 'Line 1'],
  ['耳機', '耳機'],
  ['(只有括號)', '(只有括號)'],
  ['喇叭 (A) 2', '喇叭 (A) 2'],
])('名稱「%s」_標題顯示「%s」', (name, expected) => {
  expect(shortName(name)).toBe(expected)
})

test('同一個插件有縮短後同名的輸出_這幾個顯示完整名稱，其他照樣縮短', () => {
  const output = (plugin: string, name: string) => ({ name, source: { id: plugin } })
  const names = shortNames([
    output('a', '喇叭 (Realtek Audio)'),
    output('a', '喇叭 (USB DAC)'),
    output('a', '耳機 (USB DAC)'),
    output('b', '喇叭 (Realtek Audio)'),
  ])
  expect(names).toEqual(['喇叭 (Realtek Audio)', '喇叭 (USB DAC)', '耳機', '喇叭'])
})
