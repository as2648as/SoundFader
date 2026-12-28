import { expect, test } from 'vitest'
import { lanes, wiredChannels } from './lanes.ts'

const EIGHT = ['1', '2', '3', '4', '5', '6', '7', '8']

test('兩個聲道以內_固定畫左右兩條', () => {
  expect(lanes(1)).toEqual([0, 1])
  expect(lanes(2, new Set([1]))).toEqual([0, 1])
})

test('多聲道的輸出_只畫有接線的聲道', () => {
  expect(lanes(8, new Set([0, 1, 4, 5]))).toEqual([0, 1, 4, 5])
  expect(lanes(8, new Set())).toEqual([0, 1])
})

test('沒有接線資料的多聲道_全部都畫', () => {
  expect(lanes(6)).toEqual([0, 1, 2, 3, 4, 5])
})

test('接線的聲道_合併所有推桿的路由，沒有指定的用預設接法', () => {
  const routes = [
    { source: 'game', channels: [{ from: '3', to: '5' }, { from: '4', to: '6' }] },
    { source: 'mic', channels: [] },
  ]
  expect([...wiredChannels(EIGHT, routes, () => ['1'])].sort()).toEqual([0, 1, 4, 5])
})
