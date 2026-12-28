import { expect, test } from 'vitest'
import { moveImage, placeImage, type ImageLook } from './backdrop.ts'

const VIEW = { width: 1000, height: 500 }
const SQUARE = { width: 200, height: 200 }
const look = (change: Partial<ImageLook> = {}): ImageLook => ({ fit: 'fill', zoom: 100, x: 50, y: 50, ...change })

test.each([
  ['填滿視窗', look(), { left: 0, top: -250, scale: 5 }],
  ['填滿並靠下', look({ y: 100 }), { left: 0, top: -500, scale: 5 }],
  ['放大兩倍', look({ zoom: 200 }), { left: -500, top: -750, scale: 10 }],
  ['完整顯示', look({ fit: 'contain' }), { left: 250, top: 0, scale: 2.5 }],
  ['完整顯示並靠左', look({ fit: 'contain', x: 0 }), { left: 0, top: 0, scale: 2.5 }],
])('%s_圖片放在對應的位置', (_name, change, expected) => {
  expect(placeImage(VIEW, SQUARE, change)).toEqual(expected)
})

test('移動圖片_跟著移動的距離，停在邊緣', () => {
  // 上下超出 500px，往下移 100px 是五分之一
  expect(moveImage(VIEW, SQUARE, look(), 0, 100)).toEqual({ x: 50, y: 30 })
  expect(moveImage(VIEW, SQUARE, look(), 40, -900)).toEqual({ x: 50, y: 100 })
  // 圖片比視窗小時，往右移就是往右對齊
  expect(moveImage(VIEW, SQUARE, look({ fit: 'contain' }), 50, 0)).toEqual({ x: 60, y: 50 })
})
