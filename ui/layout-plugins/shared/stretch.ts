/** 依內容排好後，放大填滿看得到的區域，但有上限。 */
import type { Direction, Group, Size } from '../api.ts'
import {
  columnsIn,
  columnsOf,
  formFor,
  itemsOf,
  linesOf,
  naturalHeight,
  shortestLimit,
  sum,
  tallest,
  widthIn,
  type Boxes,
  type Item,
} from './flow.ts'

/** 橫向的群組最多拉高的倍數；再高推桿之間太空。 */
const TALLER = 1.35

export interface Space extends Size {
  x: number
  y: number
  gap: number
  fixedHeight: boolean
}

export function stretch(groups: readonly Group[], direction: Direction, space: Space): Boxes {
  if (groups.length === 0) return {}
  const items = itemsOf(groups, formFor(direction))
  return direction === 'vertical' ? stretchLines(items, space) : stretchColumns(items, space)
}

/** 直向：每一列一樣高，所有群組以同樣的比例加寬。 */
function stretchLines(items: Item[], { x, y, width, height, gap, fixedHeight }: Space): Boxes {
  const lines = linesOf(items, width, gap)
  const needed = tallest(items)
  const share = Math.floor((height - gap * (lines.length - 1)) / lines.length)
  const highest = Math.min(...items.map(({ max }) => max.height))
  const own = fixedHeight ? needed : Math.max(needed, Math.min(highest, share))
  const scale = Math.max(
    1,
    Math.min(
      ...items.map(({ natural, max }) => max.width / natural.width),
      ...lines.map((line) => (width - gap * (line.length - 1)) / sum(line.map((item) => widthIn(item, width)))),
    ),
  )
  const boxes: Boxes = {}
  lines.forEach((line, index) => {
    let left = x
    for (const item of line) {
      // 先補上小數計算的誤差，剛好整除時才不會少 1px
      const wide = Math.floor(widthIn(item, width) * scale + 1e-6)
      boxes[item.id] = { x: left, y: y + index * (own + gap), width: wide, height: own, form: item.form }
      left += wide + gap
    }
  })
  return boxes
}

/**
 * 依推桿數量估計的高度。欄數會影響寬度，而寬度不可以依實際的高度決定，
 * 否則量出高度後寬度又會改變。
 */
const estimated = ({ folded, count }: Item) => (folded ? 84 : 58 + 46 * count)

/** 橫向：依序分成幾欄，各欄盡量一樣長。 */
function stretchColumns(items: Item[], { x, y, width, height, gap, fixedHeight }: Space): Boxes {
  const limit = shortestLimit(items, columnsIn({ width }, gap), gap, estimated)
  const count = columnsOf(items, limit, gap, estimated).length
  const share = (width - gap * (count - 1)) / count
  const wide = Math.floor(Math.min(share, ...items.map(({ max }) => max.width)))

  const columns = columnsOf(items, shortestLimit(items, count, gap, naturalHeight), gap, naturalHeight)
  const longest = Math.max(...columns.map((column) => sum(column.map(naturalHeight))))
  const boxes: Boxes = {}
  columns.forEach((column, index) => {
    const free = (height - gap * (column.length - 1)) / longest
    const scale = fixedHeight ? 1 : Math.max(1, Math.min(TALLER, free))
    let top = y
    for (const item of column) {
      const needed = item.natural.height
      const own = item.folded ? needed : Math.max(needed, Math.floor(needed * scale))
      boxes[item.id] = { x: x + index * (wide + gap), y: top, width: wide, height: own, form: item.form }
      top += own + gap
    }
  })
  return boxes
}
