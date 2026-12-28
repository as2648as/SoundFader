import type { Group, Input, LayoutPlugin } from '../../../ui/layout-plugins/api.ts'
import { bottomOf, itemsOf, tallest, type Boxes } from '../shared/flow.ts'
import { stretch } from '../shared/stretch.ts'

/** 側欄旁邊至少留這麼寬；不夠時側欄改放在上面。 */
const REST_WIDTH = 300

/** 收合側欄：折疊的群組在側邊排成一欄，展開的填滿其餘的空間。 */
export const side: LayoutPlugin = {
  api: 1,
  id: 'side',
  name: { en: 'Collapsed aside', 'zh-TW': '收合側欄', 'zh-CN': '收合侧栏', ja: 'たたんでサイドへ' },
  icon: 'M1 1h8v4H1zM1 7h8v4H1zM1 13h8v4H1zM12 1h21v20H12z',
  options: [
    {
      key: 'side',
      label: { en: 'Sidebar', 'zh-TW': '側欄位置', 'zh-CN': '侧栏位置', ja: 'サイドの位置' },
      type: 'choice',
      choices: [
        { value: 'left', label: { en: 'Left', 'zh-TW': '左側', 'zh-CN': '左侧', ja: '左' } },
        { value: 'right', label: { en: 'Right', 'zh-TW': '右側', 'zh-CN': '右侧', ja: '右' } },
      ],
      default: 'left',
    },
  ],
  edit: { move: 'order' },
  usesFaderHeight: true,
  arrange(input) {
    const aside = input.groups.filter(({ folded, forms }) => folded && forms.line)
    const allFolded = input.groups.every(({ folded }) => folded)
    const boxes = aside.length === 0 || allFolded ? fillWith(input, input.groups, {}) : beside(input, aside)
    return { height: bottomOf(boxes), boxes }
  },
}

function fillWith({ area, gap, direction, fixedHeight }: Input, groups: readonly Group[], space: Partial<Input['area'] & { x: number; y: number }>) {
  return stretch(groups, direction, { ...area, x: 0, y: 0, gap, fixedHeight, ...space })
}

function beside(input: Input, aside: readonly Group[]): Boxes {
  const { area, gap, options } = input
  const lines = itemsOf(aside, 'line')
  const { natural, min } = lines[0]
  const height = tallest(lines)
  const isNarrow = area.width < natural.width + gap + REST_WIDTH
  const columns = isNarrow ? Math.max(1, Math.floor((area.width + gap) / (min.width + gap))) : 1
  const width = isNarrow ? Math.floor((area.width - gap * (columns - 1)) / columns) : natural.width
  const isRight = options.side === 'right' && !isNarrow

  const boxes: Boxes = {}
  lines.forEach(({ id, form }, index) => {
    const x = isRight ? area.width - width : (index % columns) * (width + gap)
    boxes[id] = { x, y: Math.floor(index / columns) * (height + gap), width, height, form }
  })
  const open = input.groups.filter((group) => !aside.includes(group))
  const top = Math.ceil(lines.length / columns) * (height + gap)
  const rest = isNarrow
    ? { y: top, height: area.height - top }
    : { x: isRight ? 0 : width + gap, width: area.width - width - gap }
  return { ...boxes, ...fillWith(input, open, rest) }
}
