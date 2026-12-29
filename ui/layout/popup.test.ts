import { expect, test } from 'vitest'
import { placeBeside, placeMenu, placePadMenu } from './popup.ts'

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

test.each([
  ['狀態列的按鈕_開在上方', { left: 30, top: 493, width: 28, height: 24 }, { left: 30, top: 283 }],
  ['靠近右邊_往回移', { left: 370, top: 493, width: 28, height: 24 }, { left: 192, top: 283 }],
  ['上方放不下_開在下方', { left: 30, top: 60, width: 28, height: 24 }, { left: 30, top: 94 }],
])('內容的位置：%s', (_case, button, place) => {
  expect(placeBeside(button, { width: 200, height: 200 }, panel)).toEqual(place)
})
