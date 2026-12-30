import { describe, expect, test } from 'vitest'
import { isHeld, keysOf, labelOf, type KeyState } from './keys.ts'

const event = (code: string, ...held: ('ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey')[]): KeyState => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...Object.fromEntries(held.map((one) => [one, true])),
})

test('按下一組_依固定的順序寫出組合鍵與位置，和先按哪個無關', () => {
  expect(keysOf(event('KeyM', 'metaKey', 'shiftKey', 'altKey', 'ctrlKey'))).toBe('Ctrl+Alt+Shift+Win+KeyM')
  expect(keysOf(event('F13'))).toBe('F13')
})

test('只按組合鍵，或不知道是哪個鍵_不是一組按鍵', () => {
  for (const code of ['ControlLeft', 'AltRight', 'ShiftLeft', 'MetaRight', '']) expect(keysOf(event(code, 'ctrlKey'))).toBeNull()
})

describe('是否還按著', () => {
  const keys = 'Ctrl+Alt+KeyM'

  test.each([
    ['放開主要的按鍵', { ...event('KeyM', 'ctrlKey', 'altKey'), type: 'keyup' }],
    ['放開 Ctrl', { ...event('ControlLeft', 'altKey'), type: 'keyup' }],
    ['放開 Alt', { ...event('AltLeft', 'ctrlKey'), type: 'keyup' }],
    // 放開時沒有收到事件，下一個事件就看得出來
    ['之後的事件已經沒有 Ctrl', { ...event('KeyA', 'altKey'), type: 'keydown' }],
  ])('%s_不算按著', (_, after) => expect(isHeld(keys, after)).toBe(false))

  test.each([
    ['重複送出', { ...event('KeyM', 'ctrlKey', 'altKey'), type: 'keydown' }],
    ['另外按下 Shift', { ...event('ShiftLeft', 'ctrlKey', 'altKey', 'shiftKey'), type: 'keydown' }],
    ['放開不相關的按鍵', { ...event('KeyA', 'ctrlKey', 'altKey'), type: 'keyup' }],
  ])('%s_仍算按著', (_, after) => expect(isHeld(keys, after)).toBe(true))
})

test('顯示的字_依目前的鍵盤配置，拿不到配置時用美式鍵盤', () => {
  const german = new Map([['KeyZ', 'y'], ['Semicolon', 'ö']])
  expect(labelOf('Ctrl+KeyZ', german)).toBe('Ctrl+Y')
  expect(labelOf('Semicolon', german)).toBe('Ö')
  expect(labelOf('Ctrl+KeyZ', null)).toBe('Ctrl+Z')
  expect(labelOf('Alt+Digit1', null)).toBe('Alt+1')
  expect(labelOf('Shift+Semicolon', null)).toBe('Shift+;')
  expect(labelOf('Ctrl+ArrowUp', null)).toBe('Ctrl+↑')
  expect(labelOf('F24', german)).toBe('F24')
})
