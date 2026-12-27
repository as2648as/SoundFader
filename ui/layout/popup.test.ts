import { expect, test } from 'vitest'
import { placeMenu, placePadMenu } from './popup.ts'

const panel = { width: 400, height: 520 }

test.each([
  ['空間足夠', 50, 60, { left: 50, top: 60 }],
  ['靠近右下角', 390, 510, { left: 160, top: 212 }],
  ['靠近左上角', -5, 0, { left: 8, top: 8 }],
])('右鍵選單%s_留在視窗內', (_case, x, y, place) => {
  expect(placeMenu(x, y, { width: 232, height: 300 }, panel)).toEqual(place)
})

test('窄按鈕在最右邊_選單加寬並留在視窗內', () => {
  expect(placePadMenu({ left: 330, top: 440, width: 60, height: 42 }, panel)).toEqual({
    width: 190,
    left: 202,
    bottom: 86,
    maxHeight: 388,
  })
})
