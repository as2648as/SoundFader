import { expect, test } from 'vitest'
import { findMatrixNames, isChecked } from './check-core-names.ts'

test.each([
  ['軟體名稱', 'struct MatrixClient;'],
  ['廠商名稱', '// VB-Audio'],
  ['通訊協定', 'const PROTOCOL: &str = "VBAN-TEXT";'],
  ['連接埠', 'const PORT: u16 = 6980;'],
  ['虛擬裝置', 'let device = "VAIO1";'],
  ['裝置聲道', 'let route = "WIN1.IN[1]";'],
  ['裝置查詢指令', 'send("Slot(3).Info");'],
])('核心含有 Matrix 的%s_回報所在行', (_kind, code) => {
  expect(findMatrixNames(`fn a() {}\r\n${code}\n`)).toEqual([{ line: 2, text: code }])
})

test('核心只有通用名稱_不回報', () => {
  expect(findMatrixNames('struct Fader { input: Slot, output: Vec<Channel> }\nlet x = slots.iter();')).toEqual([])
})

test('介面要檢查_只有假資料排除', () => {
  expect(isChecked('ui/components/Fader.svelte')).toBe(true)
  expect(isChecked('ui/state/panel.svelte.ts')).toBe(true)
  expect(isChecked('ui/state/fake/data.ts')).toBe(false)
})
