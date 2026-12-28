import { expect, test } from 'vitest'
import { CHECKS } from '../../ui/layout-plugins/conformance.ts'
import { readLayouts } from '../../ui/layout-plugins/read.ts'
import manifest from './plugin.json'

const layouts = readLayouts(manifest.id, await import('./layouts.ts'))

test('範例插件同時宣告裝置與排法', () => {
  expect(manifest).toMatchObject({ run: [expect.any(String)], layouts: 'layouts.js' })
  expect(layouts.map(({ id }) => id)).toEqual(['soundfader.demo/stack'])
})

test.each(CHECKS)('$name', ({ run }) => expect(layouts.flatMap(run)).toEqual([]))
