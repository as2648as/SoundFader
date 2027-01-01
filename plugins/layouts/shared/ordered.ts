/** 「依序排列」的計算；清單同時顯示好幾個輸出時也用它。 */
import type { Input, Result } from '../../../ui/layout-plugins/api.ts'
import { directionOf, heightOf } from '../../../ui/layout-plugins/kit/options.ts'
import { bottomOf, formFor, itemsOf, linesOf, shortestColumnsOf, shortestLimit, sum, type Boxes, type Item } from './flow.ts'

/** 畫面底部剛好落在兩列之間時，下一列至少露出這麼多，才看得出下面還有。 */
const PEEK = 42
/** 小數計算的誤差；剛好整除時才不會少 1px。 */
const ROUNDING = 1e-6

/**
 * 輸出依序往下排，一列放幾個由 `perRow` 決定，寬度依各自需要的比例分完；null 是自動，放得下幾個就放幾個，
 * 直向時推桿縮窄一點就能少一列的話就縮窄。需要的寬度是名稱、推桿、數值與按鈕都沒有收起。
 * 放不下指定的數量時減少到放得下。
 */
export function ordered(input: Input, perRow: number | null): Result {
  const { groups, options } = input
  if (groups.length === 0) return { height: 0, boxes: {} }
  const direction = directionOf(options)
  const items = itemsOf(groups, formFor(direction))
  const isFixed = heightOf(options) !== null
  const boxes = direction === 'vertical' ? inRows(items, perRow, input, isFixed) : inColumns(items, perRow, input, isFixed)
  return { height: bottomOf(boxes), boxes }
}

const within = (count: number, most: number) => Math.max(1, Math.min(most, count))

/** 直向：同一列一樣高，推桿多的比較寬。 */
function inRows(items: Item[], perRow: number | null, { area, gap }: Input, isFixed: boolean): Boxes {
  const wide = ({ natural }: Item) => Math.min(area.width, natural.width)
  /** 推桿縮窄但還看得清楚的寬度。 */
  const snug = (item: Item) => Math.min(area.width, item.snug)
  const roomOf = (row: Item[]) => area.width - gap * (row.length - 1)
  /** 這一列用滿寬度時，每個放大或縮小幾倍。 */
  const scaleOf = (row: Item[]) => roomOf(row) / sum(row.map(wide))

  let rows: Item[][]
  if (perRow === null) {
    const countOf = (lengthOf: typeof wide) => linesOf(items, area.width, gap, lengthOf).length
    const lengthOf = countOf(snug) < countOf(wide) ? snug : wide
    rows = linesOf(items, shortestLimit(items, countOf(lengthOf), gap, lengthOf), gap, lengthOf)
  } else {
    const cut = (count: number) =>
      Array.from({ length: Math.ceil(items.length / count) }, (_, index) => items.slice(index * count, (index + 1) * count))
    const fits = (row: Item[]) => row.every((item) => item.min.width <= wide(item) * scaleOf(row))
    let count = within(perRow, items.length)
    while (count > 1 && !cut(count).every(fits)) count--
    rows = cut(count)
  }

  /** 放不下通常的寬度時，每個從看得清楚的寬度往通常的分到一樣的比例，才不會有人特別窄。 */
  const widthsOf = (row: Item[]): ((item: Item) => number) => {
    const [room, usual, least] = [roomOf(row), sum(row.map(wide)), sum(row.map(snug))]
    // 使用者指定數量時照需要的比例縮小
    if (usual <= room || perRow !== null) return (item) => wide(item) * scaleOf(row)
    return (item) => snug(item) + ((wide(item) - snug(item)) * (room - least)) / (usual - least)
  }

  const heights = isFixed
    ? rows.map(() => Math.max(...items.map(({ natural }) => natural.height)))
    : rowHeights(
        rows.map((row) => Math.max(...row.map(({ min }) => min.height))),
        rows.map((row) => Math.max(...row.map(({ max }) => max.height))),
        area.height,
        gap,
      )
  const boxes: Boxes = {}
  let y = 0
  rows.forEach((row, index) => {
    const widthOf = widthsOf(row)
    let x = 0
    row.forEach((item, at) => {
      // 小數捨去後剩下的給最後一個，右邊才會對齊
      const width = at === row.length - 1 ? area.width - x : Math.floor(widthOf(item) + ROUNDING)
      boxes[item.id] = { x, y, width, height: heights[index], form: item.form }
      x += width + gap
    })
    y += heights[index] + gap
  })
  return boxes
}

/** 全部放得下時拉高到填滿；放不下時用最矮的，並讓最後看得到的那一列被切到。 */
function rowHeights(least: number[], most: number[], available: number, gap: number): number[] {
  const room = available - gap * (least.length - 1)
  if (sum(least) <= room) return levelled(least, most, room)
  let end = 0
  for (let last = 0; last < least.length - 1; last++) {
    end += least[last] + (last > 0 ? gap : 0)
    if (end >= available + PEEK) break
    // 下一列露出的不夠多，或這一列只被切掉一點點
    if (end <= available - PEEK - gap) continue
    const more = Math.ceil((available + PEEK - end) / (last + 1))
    return least.map((height, index) => (index <= last ? Math.max(height, Math.min(most[index], height + more)) : height))
  }
  return least
}

/** 每一列盡量一樣高，不超過各自的上下限，總共不超過 `room`。 */
function levelled(least: number[], most: number[], room: number): number[] {
  const at = (level: number) => least.map((height, index) => Math.max(height, Math.min(most[index], level)))
  let low = Math.floor(Math.min(...least))
  let high = Math.ceil(Math.max(...most))
  while (low < high) {
    const middle = Math.ceil((low + high) / 2)
    if (sum(at(middle)) <= room) low = middle
    else high = middle - 1
  }
  const heights = at(low)
  let spare = Math.floor(room - sum(heights))
  return heights.map((height, index) => (spare > 0 && height < most[index] ? (spare--, height + 1) : height))
}

/** 橫向：每個一樣寬，放到目前最短的一欄；每一欄各自拉高到看得到的高度。 */
function inColumns(items: Item[], perRow: number | null, { area, gap }: Input, isFixed: boolean): Boxes {
  const fitting = (width: number) => Math.floor((area.width + gap) / (width + gap))
  const most = (side: 'min' | 'natural') => Math.max(...items.map((item) => item[side].width))
  const count = within(perRow === null ? fitting(most('natural')) : Math.min(perRow, fitting(most('min'))), items.length)
  const width = (area.width - gap * (count - 1)) / count
  const boxes: Boxes = {}
  shortestColumnsOf(items, count, gap).forEach((column, index) => {
    const x = Math.floor(index * (width + gap))
    const room = area.height - gap * (column.length - 1)
    const scale = isFixed ? 1 : Math.max(1, room / sum(column.map(({ natural }) => natural.height)))
    let y = 0
    for (const { id, form, natural, max } of column) {
      const height = Math.max(natural.height, Math.min(max.height, Math.floor(natural.height * scale)))
      boxes[id] = { x, y, width: Math.floor(width), height, form }
      y += height + gap
    }
  })
  return boxes
}
