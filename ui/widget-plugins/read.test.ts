import { expect, test } from 'vitest'
import type { Widget } from './api.ts'
import { readWidgets } from './read.ts'

const clock = { api: 1, id: 'clock', name: { en: 'Clock' }, mount: () => ({ update() {}, unmount() {} }) }

test('同一個插件有兩個小工具_代號加上插件，沒寫選項時是空的', () => {
  const widgets = readWidgets('com.example.a', { default: [clock, { ...clock, id: 'load' }] })
  expect(widgets.map(({ id, options }) => [id, options])).toEqual([['com.example.a/clock', []], ['com.example.a/load', []]])
})

test('插件用 class 寫小工具_mount 仍讀得到自己的內容', () => {
  class Mine {
    api = 1
    id = 'mine'
    name = { en: 'Mine' }
    text = 'drawn'
    mount(target: { text: string }) {
      target.text = this.text
    }
  }
  const [widget] = readWidgets('com.example.a', { default: [new Mine()] })
  const target = { text: '' }
  widget.mount(target as never, {} as Parameters<Widget['mount']>[1], () => {})
  expect(target.text).toBe('drawn')
})

test.each<[string, unknown, string]>([
  ['沒有預設匯出', { widgets: [clock] }, 'export default'],
  ['太多個', { default: Array.from({ length: 33 }, (_, index) => ({ ...clock, id: `w${index}` })) }, '最多 32'],
  ['代號重複', { default: [clock, clock] }, '重複'],
  ['代號有大寫', { default: [{ ...clock, id: 'Clock' }] }, '小寫'],
  ['接口版本不同', { default: [{ ...clock, api: 2 }] }, 'api'],
  ['沒有英文名稱', { default: [{ ...clock, name: { ja: '時計' } }] }, '英文'],
  ['選項不完整', { default: [{ ...clock, options: [{ id: 'a' }] }] }, 'name'],
  ['預設不顯示寫成文字', { default: [{ ...clock, hidden: 'yes' }] }, 'hidden'],
  ['沒有 mount', { default: [{ ...clock, mount: undefined }] }, 'mount'],
])('%s_說明原因並且不使用', (_, module, reason) => {
  expect(() => readWidgets('com.example.a', module)).toThrow(reason)
})
