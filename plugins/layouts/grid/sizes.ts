/** 自由網格的外框大小：依內容決定，使用者拉過時改用拉的，兩者都對齊格線並有上下限。 */
import type { Form, Group, Input } from '../../../ui/layout-plugins/api.ts'
import { formFor } from '../shared/flow.ts'
import { COLUMNS, type Cells } from './cells.ts'
import type { Arrangement, Drawn, Shape } from './saved.ts'

export const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value))

/** 像素與格子的換算。格子之間都隔著 `gap`。 */
export interface Scale {
  gap: number
  column: number
  row: number
}

/** 放得下這麼多像素要幾格；先扣掉小數計算的誤差。 */
const cellsFor = (pixels: number, pitch: number, gap: number) => Math.max(1, Math.ceil((pixels + gap) / pitch - 1e-6))

/** 外框的寬或高。 */
interface Length {
  cells: number
  pixels: number
  /** 存起來的格數；null 是使用者沒有拉過，依內容決定。 */
  drawn: number | null
}

/** 一個群組目前的呈現方式與大小。 */
export interface Item {
  id: string
  group: Group
  saved: Arrangement
  form: Extract<Form, 'strips' | 'rows'>
  shape: Shape
  width: Length
  height: Length
  /** 可以拉成的大小，第一個是依內容決定的。 */
  widths: Length[]
  heights: Length[]
  size: Pick<Cells, 'w' | 'h'>
  /** 展開時的大小；折疊時拿不到，所以是估計的。用來替還沒有位置的群組找位置，折疊與展開才會放在同一個地方。 */
  open: Pick<Cells, 'w' | 'h'>
}

/** 一整排剛好平分成幾組時的寬度，每一列才會填滿。 */
const SHARES = [1, 2, 3, 4, 6, COLUMNS]

export function itemOf(group: Group, saved: Arrangement, { area, direction }: Input, { gap, column, row }: Scale): Item {
  const { id, folded, faders } = group
  const form = saved.form ?? (formFor(direction) as Item['form'])
  const { min, natural, max } = group.forms[form]!
  const across = (pixels: number) => Math.min(COLUMNS, cellsFor(pixels, column, gap))
  const down = (pixels: number) => cellsFor(pixels, row, gap)

  // 外框填滿格子，但不超過內容需要的大小。寬度不能依位置取整：位置會受高度影響，寬度不行
  const narrowest = Math.min(min.width, area.width)
  const wide = (cells: number, most = max.width) => Math.max(narrowest, Math.floor(Math.min(most, cells * column - gap)))
  const tall = (cells: number) => Math.max(min.height, Math.min(max.height, cells * row - gap))
  const [leastWide, leastTall] = [across(narrowest), down(min.height)]
  const drawnWidths = range(leastWide, Math.max(leastWide, across(max.width))).map((cells) => ({ cells, pixels: wide(cells), drawn: cells }))
  const drawnHeights = range(leastTall, Math.max(leastTall, down(max.height))).map((cells) => ({ cells, pixels: tall(cells), drawn: cells }))

  const opened = saved.drawn[form]
  // 折疊後不變的那一邊，沿用展開時拉的大小
  const kept: Drawn = folded ? [form === 'rows' ? (opened?.[0] ?? null) : null, form === 'strips' ? (opened?.[1] ?? null) : null] : [null, null]
  const autoWide = across(natural.width)
  const ownWidth =
    form === 'strips'
      ? { cells: autoWide, pixels: wide(autoWide, natural.width) } // 推桿不會變寬，填滿格子只是多出空白
      : lengthOf(drawnWidths, SHARES.find((share) => share >= autoWide)!)
  // 直向矮一點只是推桿短一點，橫向矮了就要在群組裡捲動
  const ownHeight = lengthOf(drawnHeights, form === 'strips' ? Math.round((natural.height + gap) / row) : down(natural.height))
  const widths = [{ ...(kept[0] === null ? ownWidth : lengthOf(drawnWidths, kept[0])), drawn: null }, ...drawnWidths]
  const heights = [{ ...(kept[1] === null ? ownHeight : lengthOf(drawnHeights, kept[1])), drawn: null }, ...drawnHeights]

  const shape: Shape = folded ? `${form}-folded` : form
  const [w, h] = saved.drawn[shape] ?? [null, null]
  const width = w === null ? widths[0] : lengthOf(drawnWidths, w)
  const height = h === null ? heights[0] : lengthOf(drawnHeights, h)
  const size = { w: width.cells, h: height.cells }
  const open = !folded
    ? size
    : form === 'strips'
      ? { w: opened?.[0] ?? across(Math.max(natural.width, 34 + 90 * faders.length)), h: size.h }
      : { w: size.w, h: opened?.[1] ?? down(58 + 46 * faders.length) }
  return { id, group, saved, form, shape, width, height, widths, heights, size, open }
}

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => from + index)

/** 最接近這個格數的大小。 */
const lengthOf = (lengths: readonly Length[], cells: number): Length =>
  lengths[clamp(cells - lengths[0].cells, 0, lengths.length - 1)]

/** 拖曳後最接近 `pixels` 的大小；一樣接近時維持目前的，其次是依內容決定的。 */
export const nearest = (lengths: readonly Length[], now: Length, pixels: number): Length =>
  lengths.reduce((best, one) => (Math.abs(one.pixels - pixels) < Math.abs(best.pixels - pixels) ? one : best), now)

/** 按一次方向鍵後的大小：往那個方向看得出不同的下一個。 */
export function next(lengths: readonly Length[], now: Length, by: number): Length {
  if (by === 0) return now
  const further = lengths.filter(({ pixels }) => (pixels - now.pixels) * by > 0)
  return further.reduce((best, one) => ((best.pixels - one.pixels) * by > 0 ? one : best), further[0] ?? now)
}
