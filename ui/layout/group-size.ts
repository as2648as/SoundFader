/** 總覽的群組需要多大，依裡面的推桿計算。 */
import type { GroupBox } from './arrangements.ts'

export interface StripKind {
  isMaster: boolean
  iconOnly: boolean
}

/** 直向推桿的寬度：夠用的，以及最寬的 (和 ChannelStrip 的 flex-basis 一致，並加上間距與邊線)。 */
const STRIP = {
  natural: { text: 74, icon: 62, master: 84, edges: 18 },
  max: { text: 98, icon: 90, master: 116, edges: 14 },
}
/** 再窄，標題與標籤會放不下。 */
const TITLE_WIDTH = 170

export function groupSize(
  strips: readonly StripKind[],
  direction: GroupBox['direction'],
  folded: boolean,
): Pick<GroupBox, 'min' | 'natural' | 'max'> {
  if (direction === 'horizontal') {
    const rows = strips.length
    return {
      min: { width: 150, height: 86 },
      natural: { width: 260, height: folded ? 86 : 34 + 46 * rows },
      max: { width: 640, height: folded ? 86 : Math.max(86, 44 + 78 * rows) },
    }
  }
  const total = ({ text, icon, master, edges }: (typeof STRIP)['max']) =>
    strips.reduce((width, { isMaster, iconOnly }) => width + (isMaster ? master : iconOnly ? icon : text), edges)
  return {
    min: { width: folded ? 84 : 110, height: 230 },
    natural: { width: folded ? 100 : total(STRIP.natural), height: 326 },
    max: { width: folded ? TITLE_WIDTH : Math.max(TITLE_WIDTH, total(STRIP.max)), height: 566 },
  }
}
