import { expect, test } from 'vitest'
import { sectionsOf } from './outputs.ts'

test('輸出來自不同插件_依插件第一次出現的順序分段，段內維持原本順序', () => {
  const output = (id: string, plugin: string) => ({ id, source: { id: plugin, name: `${plugin} 名稱` } })
  const sections = sectionsOf([output('a', 'x'), output('b', 'y'), output('c', 'x')])
  expect(sections.map(({ id, name, outputs }) => [id, name, outputs.map((o) => o.id)])).toEqual([
    ['x', 'x 名稱', ['a', 'c']],
    ['y', 'y 名稱', ['b']],
  ])
})
