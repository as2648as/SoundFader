/** 內建排法共用的尺寸與排列計算。 */
import type { Direction, Form, Group, Result, Size, Sizes } from '../../../ui/layout-plugins/api.ts'

export type Boxes = Result['boxes']

/** 決定好呈現方式的群組。 */
export interface Item extends Sizes {
  id: string
  folded: boolean
  /** 推桿數量，包含總輸出。 */
  count: number
  form: Form
}

export const formFor = (direction: Direction): Form => (direction === 'vertical' ? 'strips' : 'rows')

export const itemsOf = (groups: readonly Group[], form: Form): Item[] =>
  groups.map(({ id, folded, faders, forms }) => ({ id, folded, count: faders.length, form, ...forms[form]! }))

export const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0)

export const tallest = (items: readonly Item[]) => Math.max(0, ...items.map(({ natural }) => natural.height))

export const bottomOf = (boxes: Boxes) => Math.max(0, ...Object.values(boxes).map(({ y, height }) => y + height))

/** 內容需要的寬度，最多佔滿整個區域。 */
export const widthIn = (item: Item, width: number) => Math.min(width, item.natural.width)

/** 直向：放不下就換行。 */
export function linesOf(items: readonly Item[], width: number, gap: number): Item[][] {
  const lines: Item[][] = []
  let left = -1
  for (const item of items) {
    const own = widthIn(item, width)
    if (own > left) {
      lines.push([])
      left = width
    }
    lines.at(-1)!.push(item)
    left -= own + gap
  }
  return lines
}

type HeightOf = (item: Item) => number

/** 橫向：由上往下放，超過 `limit` 就換到下一欄。 */
export function columnsOf(items: readonly Item[], limit: number, gap: number, heightOf: HeightOf): Item[][] {
  const columns: Item[][] = []
  let bottom = 0
  for (const item of items) {
    const height = heightOf(item)
    if (columns.length === 0 || bottom + height > limit) {
      columns.push([])
      bottom = 0
    }
    columns.at(-1)!.push(item)
    bottom += height + gap
  }
  return columns
}

/** 橫向：每個群組放到目前最短的一欄；等高時先放左邊。 */
export function shortestColumnsOf(items: readonly Item[], count: number, gap: number, heightOf: HeightOf): Item[][] {
  const length = Math.min(count, items.length)
  if (length === 0) return []
  const columns = Array.from({ length }, () => [] as Item[])
  const bottoms = Array(length).fill(0) as number[]
  for (const item of items) {
    let shortest = 0
    for (let index = 1; index < length; index++) if (bottoms[index] < bottoms[shortest]) shortest = index
    const column = columns[shortest]
    bottoms[shortest] += heightOf(item) + (column.length === 0 ? 0 : gap)
    column.push(item)
  }
  return columns
}

/** 最多分成 `count` 欄時，最長的一欄最短可以多高。 */
export function shortestLimit(items: readonly Item[], count: number, gap: number, heightOf: HeightOf): number {
  const heights = items.map(heightOf)
  let low = Math.ceil(Math.max(0, ...heights))
  let high = Math.max(low, Math.ceil(sum(heights) + gap * heights.length))
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (columnsOf(items, middle, gap, heightOf).length <= count) high = middle
    else low = middle + 1
  }
  return low
}

export const naturalHeight: HeightOf = ({ natural }) => natural.height

/** 橫向的群組至少這麼寬，推桿才好操作。 */
const COLUMN_WIDTH = 290

/** 橫向放得下幾欄。 */
export const columnsIn = ({ width }: Pick<Size, 'width'>, gap: number) =>
  Math.max(1, Math.floor((width + gap) / (COLUMN_WIDTH + gap)))
