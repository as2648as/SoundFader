import { expect, test } from 'vitest'
import { groupSize } from './group-size.ts'

const text = { isMaster: false, iconOnly: false }
const icon = { isMaster: false, iconOnly: true }
const master = { isMaster: true, iconOnly: false }

test('直向_依推桿的數量與種類決定寬度', () => {
  // 18 + 74 × 2 + 84；14 + 98 × 2 + 116
  expect(groupSize([text, text, master], 'vertical', false)).toMatchObject({ natural: { width: 250 }, max: { width: 326 } })
  expect(groupSize([icon, icon, master], 'vertical', false)).toMatchObject({ natural: { width: 226 }, max: { width: 310 } })
})

test('直向只剩總輸出_留得下標題的寬度', () => {
  expect(groupSize([master], 'vertical', false).max.width).toBe(170)
  expect(groupSize([text, text, text, master], 'vertical', true).max.width).toBe(170)
})

test('橫向_高度依推桿的數量，折疊後只剩一列', () => {
  expect(groupSize([text, text, master], 'horizontal', false).natural.height).toBe(172)
  expect(groupSize([text, text, master], 'horizontal', true).natural.height).toBe(86)
})
