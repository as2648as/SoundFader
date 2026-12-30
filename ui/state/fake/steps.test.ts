import { expect, test } from 'vitest'
import { revert } from './steps.ts'

const layout = (options: object, pads: object = {}) => ({ pads, settings: { layout: 'a/fill', layoutOptions: options } })

test('復原當時新增的選項_保留之後自己改的，和核心相同', () => {
  const [before, after] = [layout({}), layout({ 'a/fill': { direction: 'vertical', columns: '3' } })]
  const now = layout({ 'a/fill': { direction: 'vertical', columns: '2', verticalHeight: 300 } })
  expect(revert(before, after, now)).toEqual(layout({ 'a/fill': { columns: '2', verticalHeight: 300 } }))
  // 沒有剩下的就整份拿掉
  expect(revert(before, after, after)).toEqual(before)
})

test('復原當時新增的一層裡還有一層_只拿掉沒有再改的部分', () => {
  const data = (saved?: object) => ({ groups: { g: { layoutData: saved ? { 'a/grid': saved } : {} } } })
  const now = data({ at: { x: 1, y: 9 }, size: 3 })
  expect(revert(data(), data({ at: { x: 1, y: 2 }, size: 3 }), now)).toEqual(data({ at: { y: 9 } }))
})

test('復原當時新增的按鈕_之後改過也整個拿掉，和核心相同', () => {
  const [before, after] = [layout({}), layout({}, { p1: { text: 'a', x: 0 } })]
  expect(revert(before, after, layout({}, { p1: { text: 'b', x: 0 } }))).toEqual(before)
})
