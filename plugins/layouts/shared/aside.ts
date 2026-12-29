/** 折疊的群組排成側欄，展開的填滿其餘的空間。 */
import type { Group, Input, Option } from '../../../ui/layout-plugins/api.ts'
import { directionOf, heightOf } from '../../../ui/layout-plugins/kit/options.ts'
import { itemsOf, type Boxes, type Item } from './flow.ts'
import { stretch, type Space } from './stretch.ts'

/** 側欄旁邊至少留這麼寬；不夠時側欄改放在上面。 */
const REST_WIDTH = 300

export const SIDE: Option = {
  key: 'side',
  label: { en: 'Sidebar', 'zh-TW': '側欄位置', 'zh-CN': '侧栏位置', ja: 'サイドの位置' },
  type: 'choice',
  choices: [
    { value: 'left', label: { en: 'Left', 'zh-TW': '左側', 'zh-CN': '左侧', ja: '左' } },
    { value: 'right', label: { en: 'Right', 'zh-TW': '右側', 'zh-CN': '右侧', ja: '右' } },
  ],
  default: 'left',
}

/** 可以放進側欄的群組：折疊後只剩總輸出的。 */
export const asideOf = ({ groups }: Input) => groups.filter(({ folded, forms }) => folded && forms.line)

export function fillWith(
  { area, gap, options }: Input,
  groups: readonly Group[],
  space: Partial<Pick<Space, 'x' | 'y' | 'width' | 'height'>> = {},
): Boxes {
  return stretch(groups, directionOf(options), { ...area, x: 0, y: 0, gap, fixedHeight: heightOf(options) !== null, ...space })
}

/**
 * `aside` 至少要有一個群組，其他的都放在 `rest`；視窗太窄時側欄在上面，`rest.height` 可能是負的。
 * `heightOf` 決定側欄裡每個群組多高。
 */
export function placeBeside(input: Input, aside: readonly Group[], heightOf: (item: Item, all: readonly Item[]) => number) {
  const { area, gap, options } = input
  const lines = itemsOf(aside, 'line')
  const { natural, min } = lines[0]
  const isNarrow = area.width < natural.width + gap + REST_WIDTH
  const columns = isNarrow ? Math.max(1, Math.floor((area.width + gap) / (min.width + gap))) : 1
  const width = isNarrow ? Math.floor((area.width - gap * (columns - 1)) / columns) : natural.width
  const isRight = options.side === 'right' && !isNarrow

  const boxes: Boxes = {}
  let top = 0
  for (let start = 0; start < lines.length; start += columns) {
    const row = lines.slice(start, start + columns)
    const heights = row.map((item) => heightOf(item, lines))
    row.forEach(({ id, form }, index) => {
      boxes[id] = { x: isRight ? area.width - width : index * (width + gap), y: top, width, height: heights[index], form }
    })
    top += Math.max(...heights) + gap
  }
  const rest = isNarrow
    ? { x: 0, y: top, width: area.width, height: area.height - top }
    : { x: isRight ? 0 : width + gap, y: 0, width: area.width - width - gap, height: area.height }
  const open = input.groups.filter((group) => !aside.includes(group))
  return {
    boxes: { ...boxes, ...fillWith(input, open, rest) },
    /** 側欄以外的空間。 */
    rest,
    at: isNarrow ? ('top' as const) : isRight ? ('right' as const) : ('left' as const),
  }
}
