import { expect, test } from 'vitest'
import { formsOf, sizesOf, type Content } from './group-size.ts'

const text = { isMaster: false, iconOnly: false }
const icon = { isMaster: false, iconOnly: true }
const master = { isMaster: true, iconOnly: false }
const content = (strips: Content['strips'], change: Partial<Content> = {}): Content => ({
  strips,
  masterOnly: false,
  fixed: { vertical: null, horizontal: null },
  ...change,
})

test('直向_依推桿的數量與種類決定寬度，只有總輸出時留得下標題', () => {
  const width = (all: Content) => sizesOf('strips', all).natural.width
  // 18 + 90 × 2 + 106、18 + 82 × 2 + 106
  expect(width(content([text, text, master]))).toBe(304)
  expect(width(content([icon, icon, master]))).toBe(288)
  expect(width(content([master]))).toBe(142)
  expect(width(content([master], { masterOnly: true }))).toBe(142)
})

test('只剩總輸出的群組_可以縮成一行', () => {
  expect(Object.keys(formsOf(content([text, master])))).toEqual(['strips', 'rows'])
  expect(Object.keys(formsOf(content([master], { masterOnly: true })))).toEqual(['strips', 'rows', 'line'])
})

test('量到高度後_最矮的高度不會切掉內容', () => {
  const least = (form: 'strips' | 'rows', all: Content) => sizesOf(form, all, 400).min.height
  // 直向自動高度時推桿可以從 150px 縮到 56px；固定高度時不能縮
  expect(least('strips', content([master]))).toBe(306)
  expect(least('strips', content([master], { fixed: { vertical: 212, horizontal: null } }))).toBe(400)
  // 橫向可以在群組裡捲動，折疊的只有一列
  expect(least('rows', content([text, master]))).toBe(94)
  expect(least('rows', content([master], { masterOnly: true }))).toBe(400)
})
