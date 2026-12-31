import { expect, test } from 'vitest'
import { watchErrors } from './errors.ts'

function watching() {
  const target = new EventTarget()
  const sent: string[] = []
  watchErrors(target, (text) => sent.push(text))
  const fire = (type: string, detail: object) => target.dispatchEvent(Object.assign(new Event(type), detail))
  return { sent, fire }
}

test('沒有處理的例外_送出訊息與發生的位置', () => {
  const { sent, fire } = watching()
  fire('error', { error: new TypeError('x is undefined'), message: 'Uncaught TypeError: x is undefined' })
  expect(sent).toHaveLength(1)
  expect(sent[0]).toMatch(/^TypeError: x is undefined\n\s+at .*errors\.test\.ts:\d+:\d+/)
})

test('沒有處理的 Promise 錯誤_不是 Error 的內容也送出', () => {
  const { sent, fire } = watching()
  fire('unhandledrejection', { reason: new RangeError('too far') })
  fire('unhandledrejection', { reason: 'offline' })
  expect(sent[0]).toMatch(/^Unhandled rejection: RangeError: too far\n\s+at /)
  expect(sent[1]).toBe('Unhandled rejection: offline')
})

test('沒有錯誤物件_改用瀏覽器說明的位置；太長的截短', () => {
  const { sent, fire } = watching()
  fire('error', { error: null, message: 'Script error.', filename: 'http://plugin.localhost/a.js', lineno: 3, colno: 14 })
  expect(sent[0]).toBe('Script error. (http://plugin.localhost/a.js:3:14)')
  fire('unhandledrejection', { reason: 'x'.repeat(100_000) })
  expect(sent[1]).toHaveLength(8000)
})
