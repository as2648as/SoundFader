/** 自動與固定每列幾組：外框依內容決定大小並排，不撐滿整個區域。 */
import type { Arranged, ArrangeInput, GroupBox, Rect } from './arrangements.ts'

/** 橫向的群組至少要這麼寬，推桿才好操作；再寬也只到上限。 */
const ROW_WIDTH = 290
/** 直向的群組拉高填滿視窗時的上限。 */
const FILL_HEIGHT = 480
/** 橫向的群組往上補位時，位置以幾 px 為單位。 */
const STEP = 2

const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0)

export function arrangeAuto(input: ArrangeInput): Arranged {
  const { width, gap, groups } = input
  if (groups.some(({ direction }) => direction === 'vertical')) return wrap(input)
  const fitting = Math.floor((width + gap) / (Math.min(ROW_WIDTH, width) + gap))
  return stack(input, Math.max(1, Math.min(fitting, groups.length)))
}

export function arrangeColumns(input: ArrangeInput): Arranged {
  const columns = input.columns ?? 1
  if (input.groups.some(({ direction }) => direction === 'vertical')) return table(input, columns)
  return stack(input, columns)
}

/** 橫向：每欄等寬，下一個群組放到最短的那一欄。 */
function stack({ width, gap, groups }: ArrangeInput, columns: number): Arranged {
  const column = (width - gap * (columns - 1)) / columns
  const bottoms: number[] = Array(columns).fill(0)
  const boxes: Arranged['boxes'] = {}
  for (const { id, natural, max } of groups) {
    const y = Math.min(...bottoms)
    const index = bottoms.indexOf(y)
    const own = Math.min(column, max.width)
    boxes[id] = { x: index * (column + gap) + (column - own) / 2, y, width: own, height: natural.height }
    bottoms[index] += Math.ceil((natural.height + gap) / STEP) * STEP
  }
  return { boxes, height: Math.max(...bottoms) }
}

/** 直向：依序並排，放不下就換行。 */
function wrap(input: ArrangeInput): Arranged {
  const lines: GroupBox[][] = []
  let left = 0
  for (const group of input.groups) {
    const needed = Math.min(input.width, group.max.width) + input.gap
    if (lines.length === 0 || needed > left) {
      lines.push([])
      left = input.width + input.gap
    }
    lines.at(-1)!.push(group)
    left -= needed
  }
  return place(
    input,
    lines.map((line) => line.map((group) => ({ group, width: Math.min(input.width, group.max.width) }))),
  )
}

/** 直向且固定每列幾組：同一欄對齊，欄寬依最寬的群組；放不下時最寬的先縮。 */
function table(input: ArrangeInput, columns: number): Arranged {
  const { width, gap, groups } = input
  const wanted = Array.from({ length: columns }, (_, column) =>
    Math.max(0, ...groups.filter((_, index) => index % columns === column).map(({ max }) => max.width)),
  )
  const tracks = shareWidth(width - gap * (columns - 1), wanted)
  const lines = Array.from({ length: Math.ceil(groups.length / columns) }, (_, line) =>
    tracks.map((track, column) => ({ group: groups[line * columns + column], width: track })),
  )
  return place(input, lines)
}

/** 平均分配寬度，用不到的部分讓給其他欄。 */
function shareWidth(available: number, wanted: readonly number[]): number[] {
  const shares = new Map<number, number>()
  const narrowFirst = wanted.map((width, index) => ({ width, index })).sort((a, b) => a.width - b.width)
  narrowFirst.forEach(({ width, index }, done) => {
    const share = Math.max(0, Math.min(width, available / (narrowFirst.length - done)))
    shares.set(index, share)
    available -= share
  })
  return wanted.map((_, index) => shares.get(index)!)
}

/** 由上往下放好每一列；`group` 沒有時是空的一格。 */
function place(input: ArrangeInput, lines: { group: GroupBox | undefined; width: number }[][]): Arranged {
  const { width, height, gap, align, groups } = input
  const upright = groups.filter(({ direction }) => direction === 'vertical')
  // 直向的群組一樣高，並盡量填滿看得到的高度
  const filled = Math.max(
    height === null ? 0 : Math.min(FILL_HEIGHT, Math.floor((height - gap * (lines.length - 1)) / lines.length)),
    ...upright.map(({ natural }) => natural.height),
  )
  const boxes: Record<string, Rect> = {}
  let y = 0
  for (const line of lines) {
    const free = Math.max(0, width - sum(line.map((cell) => cell.width)) - gap * (line.length - 1))
    let x = { left: 0, center: free / 2, right: free }[align]
    let tallest = 0
    for (const { group, width: cell } of line) {
      if (group) {
        const own = Math.min(cell, group.max.width)
        const fills = height !== null && group.direction === 'vertical'
        const box = { x: x + (cell - own) / 2, y, width: own, height: fills ? filled : group.natural.height }
        boxes[group.id] = box
        tallest = Math.max(tallest, box.height)
      }
      x += cell + gap
    }
    y += tallest + gap
  }
  return { boxes, height: Math.max(0, y - gap) }
}
