import type { Shape, SizeRange } from '../../../ui/style-plugins/api.ts'

/** 直向的 [最窄, 寬, 高]。高度固定，不隨視窗拉高；總覽放得比較多，所以小一點。 */
const STRIPS = { single: [62, 130, 230], group: [58, 108, 200] } as const
const ROWS = { single: 56, group: 46, folded: 40, line: 32 }

export function knobSize({ horizontal, place }: Shape): SizeRange {
  if (horizontal) return { min: [place === 'single' ? 240 : 132, ROWS[place]], natural: [322, ROWS[place]] }
  const [least, width, height] = STRIPS[place === 'single' ? 'single' : 'group']
  return { min: [least, height], natural: [width, height] }
}
