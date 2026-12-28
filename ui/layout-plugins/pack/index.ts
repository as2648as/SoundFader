import type { Input, LayoutPlugin, Text } from '../api.ts'
import {
  bottomOf,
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
} from '../shared/flow.ts'

const count = (number: number): { value: string; label: Text } => ({
  value: String(number),
  label: { en: String(number) },
})

/** 靠左貼齊：依內容的大小一個接一個放，不放大。 */
export const pack: LayoutPlugin = {
  api: 1,
  id: 'pack',
  name: { en: 'Compact', 'zh-TW': '靠左貼齊', 'zh-CN': '靠左贴齐', ja: '左詰め' },
  icon: 'M1 1h9v9H1zM12 1h5v9h-5zM1 12h6v9H1z',
  options: [
    {
      key: 'align',
      label: { en: 'Align', 'zh-TW': '對齊', 'zh-CN': '对齐', ja: '配置' },
      type: 'choice',
      choices: [
        { value: 'left', label: { en: 'Left', 'zh-TW': '靠左', 'zh-CN': '靠左', ja: '左' } },
        { value: 'center', label: { en: 'Center', 'zh-TW': '置中', 'zh-CN': '居中', ja: '中央' } },
        { value: 'right', label: { en: 'Right', 'zh-TW': '靠右', 'zh-CN': '靠右', ja: '右' } },
      ],
      default: 'left',
    },
    {
      key: 'columns',
      label: { en: 'Groups per row', 'zh-TW': '每列幾組', 'zh-CN': '每行几组', ja: '横に並べる数' },
      type: 'choice',
      choices: [
        { value: 'auto', label: { en: 'Auto', 'zh-TW': '自動', 'zh-CN': '自动', ja: '自動' } },
        ...[1, 2, 3, 4].map(count),
      ],
      default: 'auto',
    },
  ],
  edit: { move: 'order' },
  usesFaderHeight: true,
  arrange(input) {
    const { direction, groups, options } = input
    if (groups.length === 0) return { height: 0, boxes: {} }
    const items = itemsOf(groups, formFor(direction))
    const columns = options.columns === 'auto' ? null : fitting(items, Number(options.columns), input)
    const boxes = direction === 'vertical' ? packLines(items, columns, input) : packColumns(items, columns, input)
    return { height: bottomOf(boxes), boxes }
  },
}

/** 放不下指定的組數時，減少到放得下。 */
function fitting(items: readonly Item[], wanted: number, { area, gap }: Input): number {
  const narrowest = Math.max(...items.map(({ min }) => min.width))
  const most = Math.floor((area.width + gap) / (narrowest + gap))
  return Math.max(1, Math.min(wanted, items.length, most))
}

/** 這一列的左邊要留多少。 */
function indent({ area, options }: Input, used: number): number {
  const free = Math.max(0, area.width - used)
  return options.align === 'left' ? 0 : Math.floor(options.align === 'center' ? free / 2 : free)
}

/** 直向：指定組數時同一欄對齊，放不下時最寬的先縮。 */
function packLines(items: Item[], columns: number | null, input: Input): Boxes {
  const { area, gap } = input
  const boxes: Boxes = {}
  const height = tallest(items)
  const tracks = columns === null ? null : tracksFor(items, columns, area.width - gap * (columns - 1))
  const lines = tracks
    ? Array.from({ length: Math.ceil(items.length / tracks.length) }, (_, line) =>
        items.slice(line * tracks.length, (line + 1) * tracks.length),
      )
    : linesOf(items, area.width, gap)
  lines.forEach((line, index) => {
    const widths = line.map((item, column) => (tracks ? Math.min(tracks[column], item.natural.width) : widthIn(item, area.width)))
    const spaces = tracks ?? widths
    let x = indent(input, sum(spaces) + gap * (spaces.length - 1))
    line.forEach((item, column) => {
      boxes[item.id] = { x, y: index * (height + gap), width: Math.floor(widths[column]), height, form: item.form }
      x += spaces[column] + gap
    })
  })
  return boxes
}

/** 每一欄的寬度依最寬的群組；用不到的部分讓給其他欄。 */
function tracksFor(items: readonly Item[], columns: number, width: number): number[] {
  const wanted = Array.from({ length: columns }, (_, column) =>
    Math.max(...items.filter((_, index) => index % columns === column).map(({ natural }) => natural.width)),
  )
  const tracks = [...wanted]
  const narrowFirst = wanted.map((_, column) => column).sort((a, b) => wanted[a] - wanted[b])
  narrowFirst.forEach((column, done) => {
    tracks[column] = Math.min(wanted[column], Math.floor(width / (columns - done)))
    width -= tracks[column]
  })
  return tracks
}

/** 橫向：自動時由上往下放滿看得到的高度才換欄；指定組數時放到最短的一欄。 */
function packColumns(items: Item[], columns: number | null, input: Input): Boxes {
  const { area, gap } = input
  const most = columns ?? columnsIn(area, gap)
  const widest = Math.min(...items.map(({ natural, max }) => (columns === null ? natural : max).width))
  const width = Math.floor(Math.min(widest, (area.width - gap * (most - 1)) / most))
  const limit = Math.max(area.height, shortestLimit(items, most, gap, naturalHeight))
  const placed = columns === null ? columnsOf(items, limit, gap, naturalHeight) : shortestFirst(items, columns, gap)
  const left = indent(input, placed.length * (width + gap) - gap)
  const boxes: Boxes = {}
  placed.forEach((column, index) => {
    let y = 0
    for (const { id, natural, form } of column) {
      boxes[id] = { x: left + index * (width + gap), y, width, height: natural.height, form }
      y += natural.height + gap
    }
  })
  return boxes
}

function shortestFirst(items: readonly Item[], count: number, gap: number): Item[][] {
  const columns: Item[][] = Array.from({ length: count }, () => [])
  const bottoms = columns.map(() => 0)
  for (const item of items) {
    const index = bottoms.indexOf(Math.min(...bottoms))
    columns[index].push(item)
    bottoms[index] += item.natural.height + gap
  }
  return columns
}
