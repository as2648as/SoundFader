/** 依內容排好後，放大填滿看得到的區域，但有上限。 */
import type { Direction, Group, Size } from '../../../ui/layout-plugins/api.ts'
import {
  columnsIn,
  columnsOf,
  formFor,
  itemsOf,
  linesOf,
  naturalHeight,
  shortestLimit,
  shortestColumnsOf,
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

/** 直向：每列各自放大寬度，先按最小列高判斷可顯示列數，再分配高度。 */
function stretchLines(items: Item[], { x, y, width, height, gap, fixedHeight }: Space): Boxes {
  const lines = linesOf(items, width, gap)
  const minimums = lines.map((line) => Math.max(...line.map(({ min }) => min.height)))
  const maximums = lines.map((line) => Math.min(...line.map(({ max }) => max.height)))
  const heights = fixedHeight ? lines.map(() => tallest(items)) : stretchHeights(minimums, maximums, height, gap)
  const boxes: Boxes = {}
  let top = y
  lines.forEach((line, index) => {
    let naturalWidth = 0
    let maxScale = Infinity
    for (const item of line) {
      const baseWidth = widthIn(item, width)
      naturalWidth += baseWidth
      maxScale = Math.min(maxScale, item.max.width / baseWidth)
    }
    const scale = Math.max(1, Math.min(maxScale, (width - gap * (line.length - 1)) / naturalWidth))
    let left = x
    for (const item of line) {
      // 先補上小數計算的誤差，剛好整除時才不會少 1px
      const wide = Math.floor(widthIn(item, width) * scale + 1e-6)
      boxes[item.id] = { x: left, y: top, width: wide, height: heights[index], form: item.form }
      left += wide + gap
    }
    top += heights[index] + gap
  })
  return boxes
}

/** 最小列高能放進的列先完整顯示；多出的高度平均分配，並限制各列上下限。 */
function stretchHeights(minimums: number[], maximums: number[], available: number, gap: number): number[] {
  const heights = [...minimums]
  let visible = 0
  let minTotal = 0
  for (const minimum of minimums) {
    if (visible > 0 && minTotal + gap + minimum > available) break
    minTotal += minimum
    visible++
  }
  const room = available - gap * (visible - 1)
  if (room < minTotal) return heights

  let low = Infinity
  let high = 0
  for (let index = 0; index < visible; index++) {
    low = Math.min(low, minimums[index])
    high = Math.max(high, maximums[index])
  }
  while (low < high) {
    const level = Math.ceil((low + high) / 2)
    let total = 0
    for (let index = 0; index < visible; index++) total += Math.max(minimums[index], Math.min(maximums[index], level))
    if (total <= room) low = level
    else high = level - 1
  }

  let used = 0
  for (let index = 0; index < visible; index++) {
    heights[index] = Math.max(minimums[index], Math.min(maximums[index], low))
    used += heights[index]
  }
  let spare = room - used
  for (let index = 0; index < visible && spare > 0; index++) {
    if (heights[index] < maximums[index]) {
      heights[index]++
      spare--
    }
  }
  return heights
}

/** 決定欄數用的高度估算；放置欄位時改用量得的自然高度。 */
const estimated = ({ folded, count }: Item) => (folded ? 84 : 58 + 46 * count)

/** 橫向：依序分成幾欄，各欄盡量一樣長。 */
function stretchColumns(items: Item[], { x, y, width, height, gap, fixedHeight }: Space): Boxes {
  const limit = shortestLimit(items, columnsIn({ width }, gap), gap, estimated)
  const count = columnsOf(items, limit, gap, estimated).length
  const share = (width - gap * (count - 1)) / count
  const wide = Math.floor(Math.min(share, ...items.map(({ max }) => max.width)))

  const columns = shortestColumnsOf(items, count, gap, naturalHeight)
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
