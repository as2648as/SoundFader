import { expect, test } from 'vitest'
import { arrangeAuto, arrangeColumns } from './arrange-flow.ts'
import type { ArrangeInput, GroupBox } from './arrangements.ts'

const group = (id: string, direction: GroupBox['direction'], width: number, height: number): GroupBox => ({
  id,
  direction,
  folded: false,
  min: { width: 100, height: 80 },
  natural: { width: 100, height },
  max: { width, height: 600 },
})
const input = (groups: GroupBox[], change: Partial<ArrangeInput> = {}): ArrangeInput => ({
  width: 700,
  height: 300,
  gap: 10,
  align: 'center',
  columns: null,
  groups,
  ...change,
})
const strips = (...widths: number[]) => widths.map((width, index) => group(`g${index}`, 'vertical', width, 200))
const places = ({ boxes }: ReturnType<typeof arrangeAuto>) => Object.values(boxes).map(({ x, y, width }) => [x, y, width])

test('直向沒有應用程式的群組_並排在同一列，不會一列一組', () => {
  const arranged = arrangeAuto(input(strips(170, 170, 170)))
  expect(places(arranged)).toEqual([
    [85, 0, 170],
    [265, 0, 170],
    [445, 0, 170],
  ])
})

test('直向放不下_依內容的寬度換行，每一列各自對齊', () => {
  const groups = strips(400, 200, 300)
  expect(places(arrangeAuto(input(groups)))).toEqual([
    [45, 0, 400],
    [455, 0, 200],
    [200, 210, 300],
  ])
  expect(places(arrangeAuto(input(groups, { align: 'right' }))).map(([x]) => x)).toEqual([90, 500, 400])
})

test('直向比視窗寬的群組_縮到視窗的寬度', () => {
  expect(places(arrangeAuto(input(strips(900))))).toEqual([[0, 0, 700]])
})

test.each([
  ['一列時填滿看得到的高度', 300, 1, 300],
  ['視窗很高時有上限', 900, 1, 480],
  ['兩列時平分', 510, 5, 250],
  ['空間不足時維持內容的高度', 300, 5, 200],
  ['推桿高度固定時維持內容的高度', null, 1, 200],
])('直向的群組%s', (_case, height, count, expected) => {
  const { boxes } = arrangeAuto(input(strips(...Array(count).fill(170)), { height }))
  expect(new Set(Object.values(boxes).map((box) => box.height))).toEqual(new Set([expected]))
})

test('橫向_每欄至少 290px 且等寬，後面的群組補到最短的一欄', () => {
  const heights = [200, 100, 150]
  const arranged = arrangeAuto(input(heights.map((height, index) => group(`g${index}`, 'horizontal', 640, height))))
  expect(places(arranged)).toEqual([
    [0, 0, 345],
    [355, 0, 345],
    [355, 110, 345],
  ])
})

test('橫向很寬_群組到上限就不再變寬，在自己的欄內置中', () => {
  const arranged = arrangeColumns(input([group('a', 'horizontal', 640, 100)], { width: 1000, columns: 1 }))
  expect(places(arranged)).toEqual([[180, 0, 640]])
})

test('直向固定每列兩組_同一欄對齊，放不下時寬的先縮', () => {
  const wide = arrangeColumns(input(strips(300, 200, 200), { columns: 2 }))
  expect(places(wide)).toEqual([
    [95, 0, 300],
    [405, 0, 200],
    [145, 210, 200],
  ])
  const narrow = arrangeColumns(input(strips(600, 200), { width: 510, columns: 2 }))
  expect(places(narrow)).toEqual([
    [0, 0, 300],
    [310, 0, 200],
  ])
})
