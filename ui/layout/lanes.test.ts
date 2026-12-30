import { expect, test } from 'vitest'
import { lanes } from './lanes.ts'

test('單聲道_固定畫左右兩條', () => {
  expect(lanes(1)).toEqual([0, 1])
})

test('多聲道_全部都畫', () => {
  expect(lanes(6)).toEqual([0, 1, 2, 3, 4, 5])
})
