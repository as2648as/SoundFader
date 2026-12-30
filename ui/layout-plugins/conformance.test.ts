/** 主程式自己的備用排法，以及用到每一種動作的測試用排法；內建的在 plugins/layouts/layouts.test.ts。 */
import { describe, expect, test } from 'vitest'
import { FALLBACK_LAYOUT } from '../layout/fallback.ts'
import type { LayoutPlugin } from './api.ts'
import { CHECKS } from './conformance.ts'
import { createTestCells } from './test-cells.ts'

describe.each([FALLBACK_LAYOUT, createTestCells()].map((plugin) => [plugin.id, plugin] as const))('排法 %s', (_, plugin) => {
  const [actions, ...others] = CHECKS.toReversed()
  test.each(others)('$name', ({ run }) => expect(run(plugin)).toEqual([]))
  // 每個情境都要執行全部的動作，電腦忙碌時會比較久
  test(actions.name, () => expect(actions.run(plugin)).toEqual([]), 30_000)
})

test('標示不能移動與縮放時_不檢查這些動作，其他動作照樣檢查', () => {
  const plugin: LayoutPlugin = {
    ...FALLBACK_LAYOUT,
    edit: { move: 'free', resize: true },
    actions: [{ key: 'reset', label: { en: 'Start over' }, scope: 'overview', edit: true }],
    arrange: (input) => ({ ...FALLBACK_LAYOUT.arrange(input), locked: { en: 'Not now' } }),
    change: (_, { kind }) => {
      if (kind !== 'action') throw new Error(kind)
      return {}
    },
  }
  expect(CHECKS.flatMap(({ run }) => run(plugin))).toEqual([])
  const failing = CHECKS.flatMap(({ run }) => run({ ...plugin, change: () => { throw new Error('壞掉') } }))
  expect(failing.join('\n')).toContain('"reset"')
})

/** 檢查指令給寫插件的人用，壞掉的排法一定要列得出來。 */
test.each<[string, Partial<LayoutPlugin>, string]>([
  ['重疊', { arrange: ({ groups }) => ({ height: 900, boxes: Object.fromEntries(groups.map(({ id }) => [id, { x: 0, y: 0, width: 90, height: 900, form: 'rows' }])) }) }, '重疊'],
  ['修改輸入', { arrange: (input) => { input.groups.reverse(); return FALLBACK_LAYOUT.arrange(input) } }, 'TypeError'],
  ['每次結果不同', { arrange: (input) => ({ ...FALLBACK_LAYOUT.arrange(input), guides: { columns: Math.random(), rowHeight: 1 } }) }, '結果不同'],
  ['挑到別的群組的推桿', { select: ({ groups }) => (groups[1] ? { [groups[0].id]: [groups[1].faders[0].id] } : {}) }, '沒有推桿'],
  ['存的內容太大', { change: ({ groups }) => ({ data: { [groups[0].id]: 'x'.repeat(3000) } }), actions: [{ key: 'reset', label: { en: 'Start over' }, scope: 'overview' }] }, '超過 2 KB'],
  ['折疊後排不出來', { edit: { toggle: true }, change: (_, action) => ({ folded: { [(action as { id: string }).id]: true } }), arrange: (input) => { if (input.groups.some(({ folded }) => folded)) throw new Error('折疊壞掉'); return FALLBACK_LAYOUT.arrange(input) } }, '"toggle"'],
  ['動作拋出錯誤', { actions: [{ key: 'pin', label: { en: 'Pin' }, scope: 'group' }], change: () => { throw new Error('動作壞掉') } }, '動作壞掉'],
  ['蓋到區塊的標題', { arrange: (input) => { const result = FALLBACK_LAYOUT.arrange(input); return { ...result, height: result.height + 28, sections: [{ id: 'all', title: { en: 'All' }, x: 0, y: 0, width: input.area.width, height: result.height + 28 }] } } }, '標題'],
  ['說明蓋到群組', { arrange: (input) => { const result = FALLBACK_LAYOUT.arrange(input); return { ...result, note: { text: { en: 'Empty' }, x: 0, y: 0, width: input.area.width, height: Math.max(1, result.height) } } } }, 'note 和 g0 重疊'],
  ['看不懂存的內容', { arrange: (input) => { if (input.shared !== null) throw new Error('壞掉'); return FALLBACK_LAYOUT.arrange(input) } }, '壞掉'],
])('%s_檢查列出原因', (_, change, reason) => {
  const plugin = { ...FALLBACK_LAYOUT, ...change }
  expect(CHECKS.flatMap(({ run }) => run(plugin)).join('\n')).toContain(reason)
})
