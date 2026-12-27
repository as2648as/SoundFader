import { expect, test } from 'vitest'
import {
  cellsMoved,
  freeCells,
  insideGrid,
  isFree,
  maxRows,
  movePad,
  resizePad,
  shownFontSize,
  type PlacedPad,
} from './pads.ts'

const pad = (id: string, x: number, y: number, w = 2, h = 1): PlacedPad => ({ id, x, y, w, h })
const always = () => true

test('按鈕移到空格_放在該格', () => {
  expect(movePad('a', 4, 1, [pad('a', 0, 0), pad('b', 2, 0)], 2)).toEqual([pad('a', 4, 1)])
})

test('按鈕壓到同樣大小的另一顆_兩顆對調', () => {
  expect(movePad('a', 2, 0, [pad('a', 0, 0), pad('b', 2, 0)], 1)).toEqual([pad('a', 2, 0), pad('b', 0, 0)])
})

test('按鈕壓到換不過去的另一顆_不能放', () => {
  // b 有 4 欄寬，換到 a 的位置會蓋到 c
  const pads = [pad('a', 0, 0), pad('c', 2, 0), pad('b', 4, 0, 4)]
  expect(movePad('a', 4, 0, pads, 1)).toBeNull()
})

test('按鈕同時壓到兩顆_不能放', () => {
  expect(movePad('a', 3, 0, [pad('a', 0, 0), pad('b', 2, 0), pad('c', 4, 0)], 1)).toBeNull()
})

test.each([
  ['超出右邊', pad('a', 7, 0)],
  ['超出下方', pad('a', 0, 2)],
  ['左邊是負的', pad('a', -1, 0)],
])('按鈕%s_不算空位', (_case, area) => {
  expect(isFree(area, [], 2)).toBe(false)
})

test('放大到會蓋住旁邊的按鈕_停在最接近又放得下的大小', () => {
  expect(resizePad('a', 4, 1, [pad('a', 0, 0), pad('b', 3, 0)], 1, always)).toEqual(pad('a', 0, 0, 3))
})

test('縮小到文字放不下_停在文字還放得下的大小', () => {
  expect(resizePad('a', 1, 1, [pad('a', 0, 0, 4)], 1, (w) => w >= 3)).toEqual(pad('a', 0, 0, 3))
})

test.each([
  ['矮視窗', 380, [], 1],
  ['一般視窗', 440, [], 2],
  ['很高的視窗', 2000, [], 4],
  ['已經用到第三列的矮視窗', 380, [pad('a', 0, 2)], 3],
])('%s_按鈕區列數上限正確', (_case, height, pads, rows) => {
  expect(maxRows(height, 336, pads)).toBe(rows)
})

test('還沒放按鈕的格子_逐格列出', () => {
  expect(freeCells([pad('a', 0, 0, 7), pad('b', 0, 1, 6)], 2)).toEqual([
    { x: 7, y: 0 },
    { x: 6, y: 1 },
    { x: 7, y: 1 },
  ])
})

test('拖曳超過半格_換到下一格，並留在格線內', () => {
  // 812 寬、間距 4 時一欄是 102，一列是 50
  expect(cellsMoved(52, -26, 812, 4)).toEqual({ columns: 1, rows: -1 })
  expect(cellsMoved(50, 24, 812, 4)).toEqual({ columns: 0, rows: 0 })
  expect(insideGrid(pad('a', 7, -1, 2), 2)).toEqual({ x: 6, y: 0 })
})

test('文字放不下_縮小顯示的字但不低於 9px', () => {
  expect(shownFontSize(14, (size) => size > 11)).toBe(11)
  expect(shownFontSize(14, () => true)).toBe(9)
  expect(shownFontSize(14, () => false)).toBe(14)
})
