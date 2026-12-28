import { expect, test } from 'vitest'
import { allPairs, channelSuffix, defaultPairs, directPairs, dropsRoutes, togglePair } from './routes.ts'

const LEFT_RIGHT = ['L', 'R']
const pairs = (...list: string[]) => list.map((pair) => ({ from: pair.split('>')[0], to: pair.split('>')[1] }))

test('單聲道的來源_接到左右兩邊', () => {
  expect(defaultPairs(['1'], LEFT_RIGHT, [])).toEqual(pairs('1>L', '1>R'))
})

test('立體聲的來源_左對左右對右', () => {
  expect(defaultPairs(['L', 'R'], LEFT_RIGHT, [])).toEqual(pairs('L>L', 'R>R'))
})

test('多聲道的來源前兩個聲道已有推桿_預設接下一對', () => {
  expect(defaultPairs(['1', '2', '3', '4'], LEFT_RIGHT, pairs('1>L', '2>R'))).toEqual(pairs('3>L', '4>R'))
})

test('來源的聲道都有推桿_沒有可用的接法', () => {
  expect(defaultPairs(['L', 'R'], LEFT_RIGHT, pairs('R>R'))).toBeNull()
})

test('全部聲道_依序一對一接上兩邊都有的聲道', () => {
  expect(directPairs(['1', '2', '3', '4'], ['a', 'b', 'c'])).toEqual(pairs('1>a', '2>b', '3>c'))
  expect(directPairs(['1', '2', '3', '4'], LEFT_RIGHT)).toBeNull()
})

test('名稱後面的聲道_第三聲道以後才標示，連續的寫成範圍', () => {
  const from = ['1', '2', '3', '4', '5', '6']
  expect(channelSuffix(from, pairs('1>L', '2>R'))).toBeNull()
  expect(channelSuffix(from, pairs('3>L', '4>R'))).toBe('3+4')
  expect(channelSuffix(from, pairs('1>1', '2>2', '3>3', '4>4', '6>6'))).toBe('1–4+6')
})

test('勾選聲道_依來源與輸出的順序排列', () => {
  const all = allPairs(LEFT_RIGHT, LEFT_RIGHT)
  expect(togglePair(pairs('R>R'), { from: 'L', to: 'L' }, all)).toEqual(pairs('L>L', 'R>R'))
  expect(togglePair(pairs('L>L', 'R>R'), { from: 'L', to: 'L' }, all)).toEqual(pairs('R>R'))
})

test('變更來源_換掉來源或少了聲道才算移除原本的接法', () => {
  const mic = { source: 'mic', channels: pairs('L>L', 'R>R') }
  const chat = { source: 'chat', channels: pairs('L>L', 'R>R') }
  expect(dropsRoutes([mic], [chat])).toBe(true)
  expect(dropsRoutes([mic], [{ ...mic, channels: pairs('L>L') }, chat])).toBe(true)
  expect(dropsRoutes([mic], [chat, mic])).toBe(false)
  expect(dropsRoutes([mic], [{ ...mic, channels: pairs('L>L', 'L>R', 'R>R') }])).toBe(false)
})
