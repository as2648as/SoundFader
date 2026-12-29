import { expect, test } from 'vitest'
import { applied, casesFor, CHECKS } from '../../ui/layout-plugins/conformance.ts'
import { readLayouts } from '../../ui/layout-plugins/read.ts'
import manifest from './plugin.json'

const layouts = readLayouts(manifest.id, await import('./layouts.ts')).filter((one) => 'arrange' in one)

test('範例插件同時宣告裝置與排法', () => {
  expect(manifest).toMatchObject({ run: [expect.any(String)], layouts: 'layouts.js' })
  expect(layouts.map(({ id }) => id)).toEqual(['soundfader.demo/stack', 'soundfader.demo/favorites'])
})

test('有一種排法同時用到挑選推桿、自行處理折疊、自己的動作與分區', () => {
  const [, favorites] = layouts
  expect(favorites).toMatchObject({ select: expect.any(Function), edit: { toggle: true }, actions: [{ scope: 'group' }, { scope: 'overview' }] })
  const input = casesFor(favorites).find(({ input: { groups } }) => groups.length === 4)!.input
  expect(favorites.arrange(input).sections).toBeUndefined()
  const change = favorites.change!(input, { kind: 'action', key: 'favorite', id: 'g1' })
  const { boxes, sections } = favorites.arrange(applied(favorites, input, change))
  expect(sections!.map(({ id }) => id)).toEqual(['favorites', 'others'])
  expect(input.groups.filter(({ id }) => boxes[id].y < sections![1].y).map(({ id }) => id)).toEqual(['g1'])
})

test.each(CHECKS)('$name', ({ run }) => expect(layouts.flatMap(run)).toEqual([]))
