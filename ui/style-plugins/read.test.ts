import { expect, test } from 'vitest'
import type { ReadyStyle } from './api.ts'
import { readStyles } from './read.ts'

const mounted = { update() {}, unmount() {} }
const style: ReadyStyle = {
  api: 1,
  id: 'bar',
  name: { en: 'Bar' },
  size: () => ({ min: [50, 100], natural: [80, 200] }),
  mount: () => mounted,
}

test('兩個插件有相同的樣式代號_識別碼不同，各自使用自己的', () => {
  const wide = (width: number): ReadyStyle => ({ ...style, size: () => ({ min: [50, 100], natural: [width, 200] }) })
  const [a] = readStyles('com.example.a', { default: [wide(81)] })
  const [b] = readStyles('com.example.b', { default: [wide(82)] })
  expect([a.id, b.id]).toEqual(['com.example.a/bar', 'com.example.b/bar'])
  const shape = { master: false, horizontal: false, place: 'group', iconOnly: false, fixed: null, titleWidth: 0, soloSpace: true } as const
  expect([a, b].map((one) => one.size(shape).natural[0])).toEqual([81, 82])
})

const choice = (change: object) => ({ options: [{ id: 'cap', name: { en: 'Cap' }, type: 'choice', items: [{ id: 'a', name: { en: 'A' } }], default: 'a', ...change }] })

test.each<[string, unknown, string]>([
  ['代號有大寫', { ...style, id: 'Bar' }, '小寫'],
  ['接口版本不同', { ...style, api: 2 }, 'api'],
  ['名稱沒有英文', { ...style, name: { ja: 'あ' } }, '英文'],
  ['沒有 size', { ...style, size: undefined }, 'size'],
  ['大小比最小的還小', { ...style, size: () => ({ min: [50, 100], natural: [40, 200] }) }, 'natural'],
  ['只有橫向的大小不正確', { ...style, size: ({ horizontal }: { horizontal: boolean }) => (horizontal ? { min: [50] } : style.size({} as never)) }, '"horizontal":true'],
  ['預設值不在選項裡', { ...style, ...choice({ default: 'b' }) }, 'default'],
  ['說明沒有英文', { ...style, ...choice({ items: [{ id: 'a', name: { en: 'A' }, note: { ja: 'あ' } }] }) }, 'note'],
  ['選項要預覽的狀態沒有宣告', { ...style, ...choice({ preview: 'loud' }) }, 'preview'],
  ['預覽的狀態寫了不認得的內容', { ...style, previews: [{ key: 'loud', name: { en: 'Loud' }, master: { overload: true } }] }, 'overload'],
  ['預覽的代號重複', { ...style, previews: [{ key: 'loud', name: { en: 'Loud' } }, { key: 'loud', name: { en: 'Loud' } }] }, '重複'],
])('%s_說明原因並且不使用', (_, value, reason) => {
  expect(() => readStyles('com.example.a', { default: [value] })).toThrow(reason)
})

test('代號重複_不使用', () => {
  expect(() => readStyles('com.example.a', { default: [style, style] })).toThrow('重複')
})
