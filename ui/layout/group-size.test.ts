import { expect, test } from 'vitest'
import { barSize } from '../style-plugins/kit/bar-size.ts'
import { formsOf, sizesOf, type Content, type StripSize } from './group-size.ts'

const bar =
  (master: boolean, iconOnly: boolean): StripSize =>
  (situation) =>
    barSize({ ...situation, master, iconOnly, titleWidth: 60, soloSpace: true })
const [text, icon, master] = [bar(false, false), bar(false, true), bar(true, false)]
/** 寬 130、高 220 的旋鈕，高度固定；橫向高 60。 */
const knob: StripSize = ({ horizontal }) => (horizontal ? { min: [200, 60], natural: [300, 60] } : { min: [130, 220], natural: [130, 220] })
const content = (strips: Content['strips'], change: Partial<Content> = {}): Content => ({
  strips,
  masterOnly: false,
  titleWidth: 124,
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

test('橫向_名稱、110 px 的操作區、數值與按鈕都放得下，再和標題取較寬的', () => {
  // 外框 18 + 框線與內距 14 + 名稱 60 + 間距 18 + 操作區 110 + 數值 38 + 按鈕 58
  expect(sizesOf('rows', content([text, master])).natural.width).toBe(316)
  expect(sizesOf('rows', content([text, master], { titleWidth: 400 })).natural.width).toBe(418)
  // 折疊後名稱已經在標題：18 + 6 + 110 + 12 + 38 + 40
  expect(sizesOf('rows', content([master], { masterOnly: true })).natural.width).toBe(224)
})

test('只剩總輸出的群組_可以縮成一行', () => {
  expect(Object.keys(formsOf(content([text, master])))).toEqual(['strips', 'rows'])
  expect(Object.keys(formsOf(content([master], { masterOnly: true })))).toEqual(['strips', 'rows', 'line'])
})

test('量到高度後_最矮的高度不會切掉內容', () => {
  const least = (form: 'strips' | 'rows', all: Content) => sizesOf(form, all, 400).min.height
  // 直向自動高度時推桿可以從 150px 縮到 110px；固定高度時不能縮
  expect(least('strips', content([master]))).toBe(360)
  expect(least('strips', content([master], { fixed: { vertical: 212, horizontal: null } }))).toBe(400)
  // 橫向可以在群組裡捲動，折疊的只有一列
  expect(least('rows', content([text, master]))).toBe(94)
  expect(least('rows', content([master], { masterOnly: true }))).toBe(400)
})

test('混用不同大小的樣式_直向以最高的決定高度，橫向每一列各自相加', () => {
  const mixed = content([text, knob, master])
  // 18 + 90 + 136 + 106；最高的是直條的 284，可以縮到直條的 244
  expect(sizesOf('strips', mixed)).toMatchObject({ min: { height: 54 + 244 }, natural: { width: 350, height: 54 + 284 } })
  // 48 + 46 + 60 + 56；捲動時至少看得到旋鈕的一列
  expect(sizesOf('rows', mixed)).toMatchObject({ min: { height: 48 + 60 }, natural: { height: 210 } })
})

test('全部是高度固定的樣式_不能拉高也不能縮短', () => {
  const { min, natural, max } = sizesOf('strips', content([knob, knob]))
  expect([min.height, natural.height, max.height]).toEqual([274, 274, 274])
})
