import { expect, test } from 'vitest'
import { findLicenseProblems, isLicenseAllowed, type Package } from './check-licenses.ts'

const ALLOWED = new Set(['MIT', 'Apache-2.0', 'ISC', 'Apache-2.0 WITH LLVM-exception'])

const pkg = (values: Partial<Package>): Package => ({
  source: 'Rust',
  name: 'demo',
  version: '1.0.0',
  license: 'MIT',
  direct: false,
  ...values,
})

test.each([
  ['MIT', true],
  ['GPL-3.0-only', false],
  ['GPL-3.0-only OR MIT', true],
  ['GPL-3.0-only/MIT', true],
  ['MIT AND GPL-3.0-only', false],
  ['ISC OR MIT AND GPL-3.0-only', true],
  ['(ISC OR MIT) AND GPL-3.0-only', false],
  ['Apache-2.0 WITH LLVM-exception', true],
  ['MIT WITH LLVM-exception', false],
  ['SEE LICENSE IN LICENSE.md', false],
  ['', false],
])('授權條件為「%s」_允許結果為 %s', (expression, expected) => {
  expect(isLicenseAllowed(expression, ALLOWED)).toBe(expected)
})

test('直接使用的套件只有間接依賴才允許的授權_回報', () => {
  expect(findLicenseProblems([pkg({ license: 'ISC', direct: true })], ALLOWED, [])).toEqual([
    'Rust demo 1.0.0：ISC (直接使用)',
  ])
})

test('間接依賴是允許的寬鬆授權_不回報', () => {
  expect(findLicenseProblems([pkg({ license: 'ISC' })], ALLOWED, [])).toEqual([])
})

test('套件沒有標示授權_回報授權不明', () => {
  expect(findLicenseProblems([pkg({ license: null })], ALLOWED, [])).toEqual([
    'Rust demo 1.0.0：授權不明 (間接依賴)',
  ])
})

test('例外的套件改用其他授權_回報套件與失效的例外', () => {
  const exception = { source: 'Rust', name: 'demo', license: 'MPL-2.0', reason: '' } as const
  expect(findLicenseProblems([pkg({ license: 'MPL-2.0' })], ALLOWED, [exception])).toEqual([])
  expect(findLicenseProblems([pkg({ license: 'GPL-3.0-only' })], ALLOWED, [exception])).toEqual([
    'Rust demo 1.0.0：GPL-3.0-only (間接依賴)',
    'Rust demo：例外 (MPL-2.0) 已經用不到，請移除',
  ])
})
