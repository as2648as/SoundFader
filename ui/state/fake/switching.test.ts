/** 假核心的沿用規則要和 crates/sf-api/tests/switching.rs 相同，介面測試才可信。 */
import { expect, test } from 'vitest'
import type { Option } from '../../layout-plugins/api.ts'
import { switchOptions } from './switching.ts'

const direction = (initial: string): Option => ({
  id: 'direction',
  name: { en: 'Direction' },
  type: 'choice',
  default: initial,
  items: [
    { id: 'vertical', name: { en: 'Vertical' } },
    { id: 'horizontal', name: { en: 'Horizontal' } },
  ],
})
const height = (max: number): Option => ({ id: 'height', name: { en: 'Height' }, type: 'number', min: 50, max, default: 100 })
const DECLARED: Record<string, Option[]> = { tall: [direction('vertical'), height(600)], wide: [direction('horizontal'), height(200)] }

test.each([
  ['第一次用_沿用相同的選項與沒改過的預設值', { tall: { height: 150 } }, { direction: 'vertical', height: 150 }],
  ['值不被接受_用預設值', { tall: { height: 500 } }, { direction: 'vertical' }],
  ['用過的_不再沿用，還原後的空紀錄也算', { tall: { height: 150 }, wide: {} }, {}],
])('%s', (_, saved, expected) => {
  const options: Record<string, Record<string, string | number>> = structuredClone(saved)
  switchOptions(options, 'tall', 'wide', (id) => DECLARED[id])
  expect(options.wide).toEqual(expected)
})
