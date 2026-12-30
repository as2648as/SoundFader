import type { Shape, SizeRange } from '../../../ui/style-plugins/api.ts'
import { rowWidth } from '../../../ui/style-plugins/kit/bar-size.ts'

/** 直向的 [最窄, 寬, 高]。高度固定，不隨視窗拉高；總覽放得比較多，所以小一點。 */
const STRIPS = { single: [62, 130, 230], group: [58, 108, 200] } as const
const ROWS = { single: 56, group: 46, folded: 40, line: 32 }

/** 橫向的旋鈕加上旁邊的音量表，和直條的操作區一樣寬，換樣式時一列放的數量才相同。 */
export function knobSize(shape: Shape): SizeRange {
  const { horizontal, place } = shape
  if (horizontal) return { min: [place === 'single' ? 240 : 132, ROWS[place]], natural: [rowWidth(shape), ROWS[place]] }
  const [least, width, height] = STRIPS[place === 'single' ? 'single' : 'group']
  return { min: [least, height], natural: [width, height] }
}
