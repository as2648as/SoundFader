import { expect, test } from 'vitest'
import type { LayoutPlugin } from './api.ts'
import { readLayouts } from './read.ts'
import { createTestCells } from './test-cells.ts'

const cells = createTestCells()

test('兩個插件有相同的排法代號_識別碼不同，各自執行自己的', () => {
  const placed = (height: number): LayoutPlugin => ({ ...cells, id: 'grid', arrange: () => ({ height, boxes: {} }) })
  const [a, b] = [readLayouts('com.example.a', { default: [placed(1)] }), readLayouts('com.example.b', { default: [placed(2)] })]
    .flat()
    .filter((one) => 'arrange' in one)
  expect([a.id, b.id]).toEqual(['com.example.a/grid', 'com.example.b/grid'])
  const input = { area: { width: 1, height: 1 }, gap: 0, options: {}, groups: [], shared: null, pads: null } as const
  expect([a, b].map((one) => one.arrange({ ...input, groups: [] }).height)).toEqual([1, 2])
})

const action = (change: object) => ({ actions: [{ key: 'pin', label: { en: 'Pin' }, scope: 'group', ...change }] })
const option = (change: object) => ({ options: [{ id: 'a', name: { en: 'A' }, type: 'choice', items: [{ id: '1', name: { en: '1' } }], default: '1', ...change }] })

const view = { api: 1, id: 'mine', name: { en: 'Mine' }, icon: '', mount: () => ({ update() {}, unmount() {} }) }

test('同一個插件有兩種排法_各自保留自己的宣告，自己畫的不必有 arrange', () => {
  const layouts = readLayouts('com.example.a', { default: [cells, { ...view, pads: 'own', height: 'content' }] })
  expect(layouts.map((one) => ['arrange' in one, 'mount' in one, 'pads' in one])).toEqual([[true, false, false], [false, true, true]])
  expect(layouts[1]).toMatchObject({ id: 'com.example.a/mine', height: 'content', options: [], actions: [] })
})

test('選項的文字_可以直接寫、寫各種語言，或寫語言檔的代號，代號補上是哪個插件的', () => {
  const names = ['Side', { en: 'Side', 'zh-TW': '側邊' }, { key: 'side' }]
  const options = names.map((name, index) => option({ id: `o${index}`, name, note: name }).options[0])
  const [layout] = readLayouts('com.example.a', { default: [{ ...cells, options }] })
  const read = ['Side', { en: 'Side', 'zh-TW': '側邊' }, { key: 'side', plugin: 'com.example.a' }]
  expect(layout.options!.map(({ name, note }) => [name, note])).toEqual(read.map((name) => [name, name]))
})

test('插件用 class 寫自己畫的排法_mount 仍讀得到自己的內容', () => {
  class Mine {
    api = 1
    id = 'mine'
    name = { en: 'Mine' }
    icon = ''
    text = 'drawn'
    mount(target: { text: string }) {
      target.text = this.text
    }
  }
  const [layout] = readLayouts('com.example.a', { default: [new Mine()] })
  const target = { text: '' }
  if ('mount' in layout) layout.mount(target as never, {} as never, () => {})
  expect(target.text).toBe('drawn')
})

test.each<[string, unknown, string]>([
  ['自己畫的排法沒有打包', { default: [{ ...view, mount: undefined, component: () => {} }] }, '打包'],
  ['同時有 arrange 與 mount', { default: [{ ...cells, ...view }] }, '只能有一個'],
  ['mount 不是函式', { default: [{ ...view, mount: 'x' }] }, 'mount'],
  ['pads 不認得', { default: [{ ...view, pads: 'top' }] }, 'pads'],
  ['faders 不認得', { default: [{ ...view, faders: true }] }, 'faders'],
  ['height 不認得', { default: [{ ...view, height: 300 }] }, 'height'],
  ['自己畫的排法動作的代號重複', { default: [{ ...view, actions: [{ key: 'a', label: { en: 'A' }, scope: 'group' }, { key: 'a', label: { en: 'A' }, scope: 'group' }] }] }, '重複'],
  ['沒有預設匯出', { layouts: [cells] }, 'export default'],
  ['代號有大寫', { default: [{ ...cells, id: 'Grid' }] }, '小寫'],
  ['代號重複', { default: [cells, cells] }, '重複'],
  ['接口版本不同', { default: [{ ...cells, api: 2 }] }, 'api'],
  ['名稱沒有英文', { default: [{ ...cells, name: { ja: 'あ' } }] }, '英文'],
  ['沒有 arrange', { default: [{ ...cells, arrange: undefined }] }, 'arrange'],
  ['可以自由移動卻沒有 change', { default: [{ ...cells, change: undefined }] }, 'change'],
  ['自行處理折疊卻沒有 change', { default: [{ ...cells, edit: { toggle: true }, change: undefined }] }, 'change'],
  ['有動作卻沒有 change', { default: [{ ...cells, ...action({}), edit: {}, change: undefined }] }, 'change'],
  ['動作的代號有空白', { default: [{ ...cells, ...action({ key: 'pin it' }) }] }, '小寫'],
  ['動作的範圍不認得', { default: [{ ...cells, ...action({ scope: 'fader' }) }] }, 'scope'],
  ['動作的 edit 不是 true', { default: [{ ...cells, ...action({ edit: 'always' }) }] }, 'edit 只能是 true'],
  ['動作的代號重複', { default: [{ ...cells, actions: [...action({}).actions, ...action({}).actions] }] }, '重複'],
  ['select 不是函式', { default: [{ ...cells, select: {} }] }, 'select'],
  ['預設值不在選項裡', { default: [{ ...cells, ...option({ default: '2' }) }] }, 'default'],
  ['不認得的選項類型', { default: [{ ...cells, ...option({ type: 'color' }) }] }, 'type'],
  ['選項用舊的欄位名稱', { default: [{ ...cells, options: [{ key: 'a', label: { en: 'A' }, type: 'toggle', default: true }] }] }, '沒有 id'],
  ['文字選項放在工具列', { default: [{ ...cells, ...option({ type: 'text', default: '', bar: true }) }] }, '不能寫 bar'],
  ['文字選項的預設值太長', { default: [{ ...cells, ...option({ type: 'text', default: 'abc', maxLength: 2 }) }] }, 'maxLength'],
  ['選項的文字是空的', { default: [{ ...cells, ...option({ name: '' }) }] }, '不能是空的'],
  ['數字的範圍相反', { default: [{ ...cells, ...option({ type: 'number', min: 5, max: 1, step: 1, default: 3 }) }] }, 'min'],
])('%s_說明原因並且不使用', (_, module, reason) => {
  expect(() => readLayouts('com.example.a', module)).toThrow(reason)
})
