import { expect, test } from 'vitest'
import { fix, partsOf, release } from './split.ts'

const shown = (size: number, auto: string | null, value: string) =>
  partsOf(size, auto, value).map(({ first, last, by }) => `${first}-${last} ${by}`)

test('沒有指定的用插件判斷的，沒有列出來的一個一段', () => {
  expect(shown(6, '1-2,3', '')).toEqual(['1-2 auto', '3-3 auto', '4-4 unused', '5-5 unused', '6-6 unused'])
  expect(shown(2, null, '')).toEqual(['1-1 unused', '2-2 unused'])
})

test('指定的優先，和它重疊的只剩下沒有重疊的部分', () => {
  expect(shown(4, '1-2,3-4', '2-3')).toEqual(['1-1 auto', '2-3 user', '4-4 auto'])
  expect(shown(4, '1-4', '2')).toEqual(['1-1 auto', '2-2 user', '3-4 auto'])
})

test('接孔變少時，超過的不顯示，但指定過的留著', () => {
  expect(shown(2, '1-2', '2-3,5-6')).toEqual(['1-1 auto', '2-2 user'])
  expect(fix('2-3,5-6', [{ first: 1, last: 1 }])).toBe('1,2-3,5-6')
})

test('指定新的一段，蓋掉原本指定的重疊部分', () => {
  expect(fix('1-2,3-4', [{ first: 2, last: 3 }])).toBe('1,2-3,4')
  expect(fix('', [{ first: 1, last: 1 }, { first: 2, last: 2 }])).toBe('1,2')
})

test('不再指定一段，其他的不變', () => {
  expect(release('1,2-3', 2)).toBe('1')
})
