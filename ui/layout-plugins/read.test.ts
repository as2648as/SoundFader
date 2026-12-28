import { expect, test } from 'vitest'
import type { LayoutPlugin } from './api.ts'
import { readLayouts } from './read.ts'
import { createTestCells } from './test-cells.ts'

const cells = createTestCells()

test('兩個插件有相同的排法代號_識別碼不同，各自執行自己的', () => {
  const placed = (height: number): LayoutPlugin => ({ ...cells, id: 'grid', arrange: () => ({ height, boxes: {} }) })
  const [a] = readLayouts('com.example.a', { default: [placed(1)] })
  const [b] = readLayouts('com.example.b', { default: [placed(2)] })
  expect([a.id, b.id]).toEqual(['com.example.a/grid', 'com.example.b/grid'])
  const input = { area: { width: 1, height: 1 }, gap: 0, direction: 'vertical', fixedHeight: false, options: {}, groups: [], shared: null } as const
  expect([a, b].map((one) => one.arrange({ ...input, groups: [] }).height)).toEqual([1, 2])
})

const option = (change: object) => ({ options: [{ key: 'a', label: { en: 'A' }, type: 'choice', choices: [{ value: '1', label: { en: '1' } }], default: '1', ...change }] })

test.each<[string, unknown, string]>([
  ['沒有預設匯出', { layouts: [cells] }, 'export default'],
  ['代號有大寫', { default: [{ ...cells, id: 'Grid' }] }, '小寫'],
  ['代號重複', { default: [cells, cells] }, '重複'],
  ['接口版本不同', { default: [{ ...cells, api: 2 }] }, 'api'],
  ['名稱沒有英文', { default: [{ ...cells, name: { ja: 'あ' } }] }, '英文'],
  ['沒有 arrange', { default: [{ ...cells, arrange: undefined }] }, 'arrange'],
  ['可以自由移動卻沒有 change', { default: [{ ...cells, change: undefined }] }, 'change'],
  ['select 不是函式', { default: [{ ...cells, select: {} }] }, 'select'],
  ['預設值不在選項裡', { default: [{ ...cells, ...option({ default: '2' }) }] }, 'default'],
  ['不認得的選項類型', { default: [{ ...cells, ...option({ type: 'color' }) }] }, 'type'],
  ['數字的範圍相反', { default: [{ ...cells, ...option({ type: 'number', min: 5, max: 1, step: 1, default: 3 }) }] }, 'min'],
])('%s_說明原因並且不使用', (_, module, reason) => {
  expect(() => readLayouts('com.example.a', module)).toThrow(reason)
})
