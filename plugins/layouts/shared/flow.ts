/** 內建排法共用的尺寸，以及依序分成幾列或幾欄的計算。 */
import type { Direction, Form, Group, Result, Sizes } from '../../../ui/layout-plugins/api.ts'

export type Boxes = Result['boxes']

/** 決定好呈現方式的群組。 */
export interface Item extends Sizes {
  id: string
  form: Form
}

export const formFor = (direction: Direction): Form => (direction === 'vertical' ? 'strips' : 'rows')

export const itemsOf = (groups: readonly Group[], form: Form): Item[] => groups.map(({ id, forms }) => ({ id, form, ...forms[form]! }))

export const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0)

export const bottomOf = (boxes: Boxes) => Math.max(0, ...Object.values(boxes).map(({ y, height }) => y + height))

type LengthOf = (item: Item) => number

/** 依序放成一條，超過 `limit` 就換到下一條。 */
export function linesOf(items: readonly Item[], limit: number, gap: number, lengthOf: LengthOf): Item[][] {
  const lines: Item[][] = []
  let end = 0
  for (const item of items) {
    const length = lengthOf(item)
    if (lines.length === 0 || end + length > limit) {
      lines.push([])
      end = 0
    }
    lines.at(-1)!.push(item)
    end += length + gap
  }
  return lines
}

/** 最多分成 `count` 條時，最長的一條最短可以多長；照它分，每一條才會差不多滿。 */
export function shortestLimit(items: readonly Item[], count: number, gap: number, lengthOf: LengthOf): number {
  const lengths = items.map(lengthOf)
  let low = Math.ceil(Math.max(0, ...lengths))
  let high = Math.max(low, Math.ceil(sum(lengths) + gap * lengths.length))
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (linesOf(items, middle, gap, lengthOf).length <= count) high = middle
    else low = middle + 1
  }
  return low
}

/** 橫向：每個群組放到目前最短的一欄；等高時先放左邊。 */
export function shortestColumnsOf(items: readonly Item[], count: number, gap: number): Item[][] {
  const columns = Array.from({ length: Math.min(count, items.length) }, () => [] as Item[])
  const bottoms = columns.map(() => 0)
  for (const item of items) {
    const shortest = bottoms.indexOf(Math.min(...bottoms))
    bottoms[shortest] += item.natural.height + gap
    columns[shortest].push(item)
  }
  return columns
}
