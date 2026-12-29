/** 折疊的群組排成側欄，展開的填滿其餘的空間。 */
import type { Group, Input, Option, Sizes } from '../../../ui/layout-plugins/api.ts'
import { directionOf, heightOf } from '../../../ui/layout-plugins/kit/options.ts'
import type { Boxes } from './flow.ts'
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

/** 側欄的一格。展開的群組也列在側欄時，這一格是它的副本。 */
interface Aside {
  group: Group
  line: Sizes
}

/** 可以放進側欄的群組：折疊後只剩總輸出的。`keepOpen` 時展開的也要，順序才不變。 */
export const asideOf = ({ groups }: Input, keepOpen: boolean): Aside[] =>
  groups.flatMap((group) => {
    const line = group.folded ? group.forms.line : keepOpen ? group.foldedForms?.line : undefined
    return line ? [{ group, line }] : []
  })

export function fillWith(
  { area, gap, options }: Input,
  groups: readonly Group[],
  space: Partial<Pick<Space, 'x' | 'y' | 'width' | 'height'>> = {},
): Boxes {
  return stretch(groups, directionOf(options), { ...area, x: 0, y: 0, gap, fixedHeight: heightOf(options) !== null, ...space })
}

/**
 * `aside` 至少要有一個群組，展開的與不能縮成一行的都放在 `rest`；視窗太窄時側欄在上面，`rest.height` 可能是負的。
 * 側欄的群組各用自己的高度，展開最高的那一組時，其他的才不會跟著變矮。
 */
export function placeBeside(input: Input, aside: readonly Aside[]) {
  const { area, gap, options } = input
  const { natural, min } = aside[0].line
  const isNarrow = area.width < natural.width + gap + REST_WIDTH
  const columns = isNarrow ? Math.max(1, Math.floor((area.width + gap) / (min.width + gap))) : 1
  const width = isNarrow ? Math.floor((area.width - gap * (columns - 1)) / columns) : natural.width
  const isRight = options.side === 'right' && !isNarrow

  const boxes: Boxes = {}
  const copies: Boxes = {}
  let top = 0
  for (let start = 0; start < aside.length; start += columns) {
    const row = aside.slice(start, start + columns)
    row.forEach(({ group: { id, folded }, line }, index) => {
      const { height } = line.natural
      const x = isRight ? area.width - width : index * (width + gap)
      ;(folded ? boxes : copies)[id] = { x, y: top, width, height, form: 'line' }
    })
    top += Math.max(...row.map(({ line }) => line.natural.height)) + gap
  }
  const rest = isNarrow
    ? { x: 0, y: top, width: area.width, height: area.height - top }
    : { x: isRight ? 0 : width + gap, y: 0, width: area.width - width - gap, height: area.height }
  const open = input.groups.filter(({ id }) => !Object.hasOwn(boxes, id))
  return {
    boxes: { ...boxes, ...fillWith(input, open, rest) },
    /** 展開的群組留在側欄的那一格。 */
    copies,
    /** 側欄以外的空間。 */
    rest,
    at: isNarrow ? ('top' as const) : isRight ? ('right' as const) : ('left' as const),
  }
}
