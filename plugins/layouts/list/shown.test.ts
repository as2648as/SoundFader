import { describe, expect, test } from 'vitest'
import type { Json } from '../../../ui/layout-plugins/api.ts'
import { besideFor, pinnedIn, pinToggled, readSaved, shownIn, toggled, writeSaved } from './shown.ts'

const GROUPS = ['a', 'b', 'c'].map((id) => ({ id }))
const saved = (...open: string[]) => ({ open, folded: [] })

describe('主畫面顯示的輸出', () => {
  test.each([
    ['只看一個_只有選到的', 'b', [], ['b']],
    ['同時顯示_依清單的順序', 'c', ['c', 'a'], ['a', 'c']],
    ['從訊息跳到別的輸出_只看那一個', 'b', ['a', 'c'], ['b']],
    ['其中一個已經不在_略過', 'a', ['a', 'gone'], ['a']],
  ])('%s', (_name, selected, open, expected) => {
    expect(shownIn(GROUPS, selected, saved(...open))).toEqual(expected)
  })

  test('沒有任何輸出_是空的', () => {
    expect(shownIn([], null, saved('a'))).toEqual([])
  })
})

describe('同時顯示與收起', () => {
  test('加開一個_兩個都記住，選到的不變', () => {
    expect(toggled(['a'], 'a', 'b')).toEqual({ open: ['a', 'b'], selected: 'a' })
  })

  test('收起選到的_改選剩下的第一個', () => {
    expect(toggled(['a', 'b', 'c'], 'a', 'a')).toEqual({ open: ['b', 'c'], selected: 'b' })
  })

  test('收起後只剩一個_變回只看一個', () => {
    expect(toggled(['a', 'b'], 'a', 'b')).toEqual({ open: [], selected: 'a' })
  })

  test('只剩一個時收起_不變', () => {
    expect(toggled(['a'], 'a', 'a')).toEqual({ open: [], selected: 'a' })
  })
})

describe('釘選', () => {
  test('依清單的順序顯示，現在不存在的略過；一個都不在時是空的', () => {
    expect(pinnedIn(GROUPS, { open: ['c', 'gone', 'a'] })).toEqual(['a', 'c'])
    expect(pinnedIn(GROUPS, { open: ['gone'] })).toEqual([])
  })

  test('拔掉裝置期間加上或拿掉別的_還記得拔掉的那一個', () => {
    const open = ['gone', 'a']
    expect(pinToggled({ open }, ['a'], 'b')).toEqual(['gone', 'a', 'b'])
    expect(pinToggled({ open: ['gone', 'a', 'b'] }, ['a', 'b'], 'a')).toEqual(['gone', 'b'])
  })

  test('釘選的全部拔掉時加上別的_主畫面正在看的也留下', () => {
    expect(pinToggled({ open: ['gone'] }, ['b'], 'c')).toEqual(['gone', 'b', 'c'])
  })

  test.each<[string, string | null, string | null, string | null]>([
    ['選到沒有釘選的_浮出它', 'a', 'c', 'c'],
    ['選到主畫面上的_不浮出', 'c', 'b', null],
    ['原本選到的已經不在，由主程式改選_不浮出', 'gone', 'c', null],
    ['全部的輸出都消失_不浮出', 'a', null, null],
  ])('%s', (_name, before, selected, expected) => {
    expect(besideFor(GROUPS, ['a', 'b'], before, selected)).toBe(expected)
  })
})

test('存檔再讀回來_相同；沒有內容時清掉', () => {
  const both = { open: ['a', 'b'], folded: ['studio'] }
  expect(readSaved(writeSaved(both))).toEqual(both)
  expect(writeSaved({ open: [], folded: [] })).toBeNull()
})

test.each([null, 0, 'x', [], {}, { version: 2, open: ['a'] }, { version: 1, open: 'a', folded: { a: 1 } }] as Json[])('存的內容看不懂 %j_當成沒有存過', (data) => {
  expect(readSaved(data)).toEqual({ open: [], folded: [] })
})
