import { describe, expect, test } from 'vitest'
import { listWidth, placementFor, sectionsOf, shortName, stepListWidth } from './outputs.ts'

describe('選用的擺法', () => {
  test.each([
    ['auto', 820, 'list'],
    ['auto', 819, 'picker'],
    ['top', 1400, 'tabs'],
    ['top', 400, 'tabs'],
    ['left', 400, 'list'],
    ['right', 400, 'list'],
  ] as const)('輸出位置 %s 且面板寬 %i_使用 %s', (position, panelWidth, expected) => {
    expect(placementFor(position, panelWidth)).toBe(expected)
  })
})

describe('清單寬度', () => {
  test.each([
    ['放得下_照設定', 190, 1200, 190],
    ['設定超過上限_停在 320', 400, 1200, 320],
    ['超過面板的四成_縮到四成', 300, 620, 248],
    ['窄到放不下名稱_只留圖示', 109, 1200, 64],
    ['剛好放得下名稱_照設定', 110, 1200, 110],
    ['內容區剛好剩 360_照設定', 190, 550, 190],
    ['內容區剩不到 360_只留圖示', 190, 549, 64],
  ])('%s', (_name, wanted, panelWidth, expected) => {
    expect(listWidth(wanted, panelWidth)).toBe(expected)
  })

  test.each([
    ['加寬_多 10', 190, 10, 200],
    ['只留圖示時加寬_直接回到放得下名稱', 64, 10, 110],
    ['縮到放不下名稱_直接只留圖示', 110, -10, 64],
    ['已經最窄再縮_不變', 64, -10, 64],
    ['已經最寬再加_不變', 320, 10, 320],
  ])('用鍵盤%s', (_name, width, by, expected) => {
    expect(stepListWidth(width, by)).toBe(expected)
  })
})

test('輸出來自不同插件_依插件第一次出現的順序分段，段內維持原本順序', () => {
  const output = (id: string, plugin: string) => ({ id, source: { id: plugin, name: `${plugin} 名稱` } })
  const sections = sectionsOf([output('a', 'x'), output('b', 'y'), output('c', 'x')])
  expect(sections.map(({ id, name, outputs }) => [id, name, outputs.map((o) => o.id)])).toEqual([
    ['x', 'x 名稱', ['a', 'c']],
    ['y', 'y 名稱', ['b']],
  ])
})

test.each([
  ['XV272U (NVIDIA High Definition Audio)', 'XV272U'],
  ['喇叭 (Realtek(R) Audio)', '喇叭'],
  ['Topping USB Audio Device', 'Topping USB Audio Device'],
  ['A (B) C', 'A (B) C'],
  ['(未命名)', '(未命名)'],
  ['少一個括號)', '少一個括號)'],
])('名稱「%s」_縮短成「%s」', (name, expected) => {
  expect(shortName(name)).toBe(expected)
})
