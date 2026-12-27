import { expect, test } from 'vitest'
import { shortName } from './names.ts'

test.each([
  ['喇叭 (Realtek(R) Audio)', '喇叭'],
  ['VBMatrix In 1 (VB-Audio Matrix VAIO)', 'VBMatrix In 1'],
  ['耳機', '耳機'],
  ['(只有括號)', '(只有括號)'],
  ['喇叭 (A) 2', '喇叭 (A) 2'],
])('名稱「%s」_標題顯示「%s」', (name, expected) => {
  expect(shortName(name)).toBe(expected)
})
