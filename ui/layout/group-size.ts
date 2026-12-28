/** 總覽的群組用各種呈現方式需要多大。高度先估計，畫面量到後再換成實際的。 */
import type { Form, Group, Sizes } from '../layout-plugins/api.ts'

export interface StripKind {
  isMaster: boolean
  iconOnly: boolean
}

export interface Content {
  /** 目前顯示的推桿。 */
  strips: readonly StripKind[]
  /** 折疊後只剩總輸出。 */
  masterOnly: boolean
  /** 使用者固定的推桿高度；null 是自動。 */
  fixed: { vertical: number | null; horizontal: number | null }
}

/** 直向推桿的寬度，和 ChannelStrip 的 flex-basis 一致；另外加上間距與外框。 */
const STRIP = { text: 84, icon: 76, master: 100, gap: 6, edges: 18 }
/** 直向自動高度時，推桿本身通常的高度與最矮的高度。 */
const FADER = { usual: 150, least: 56 }
/** 橫向每一列的高度；總輸出比較高。 */
const ROW = { usual: 46, master: 10, most: 76, title: 48 }

const WIDTHS: Record<Form, { min: number; natural: number; max: number }> = {
  strips: { min: 110, natural: 142, max: 1.45 },
  rows: { min: 150, natural: 340, max: 560 },
  line: { min: 200, natural: 230, max: 560 },
}
const HIGHEST = 560

function widthsOf(form: Form, { strips, masterOnly }: Content) {
  if (form !== 'strips') return WIDTHS[form]
  const { min, natural: title, max } = WIDTHS.strips
  const wanted = strips.reduce(
    (width, { isMaster, iconOnly }) => width + STRIP.gap + (isMaster ? STRIP.master : iconOnly ? STRIP.icon : STRIP.text),
    STRIP.edges,
  )
  const natural = masterOnly ? title : Math.max(title, wanted)
  return { min: masterOnly ? 84 : min, natural, max: natural * max }
}

function estimatedHeight(form: Form, { strips, masterOnly, fixed }: Content): number {
  if (form === 'line') return 78
  if (form === 'strips') return 188 + (fixed.vertical ?? FADER.usual)
  if (masterOnly) return 84
  const masters = strips.filter(({ isMaster }) => isMaster).length
  return ROW.title + strips.length * (fixed.horizontal ?? ROW.usual) + masters * ROW.master
}

/** 直向只有推桿可以縮短，橫向放不下時在群組裡捲動；其他的再矮就會被切掉。 */
function leastHeight(form: Form, { masterOnly, fixed }: Content, height: number): number {
  if (form === 'strips' && fixed.vertical === null) return height - (FADER.usual - FADER.least)
  if (form === 'rows' && !masterOnly) return Math.min(height, ROW.title + ROW.usual)
  return height
}

export function sizesOf(form: Form, content: Content, height = estimatedHeight(form, content)): Sizes {
  const { min, natural, max } = widthsOf(form, content)
  const highest = { strips: HIGHEST, rows: ROW.title + ROW.most * content.strips.length, line: height }[form]
  return {
    min: { width: min, height: leastHeight(form, content, height) },
    natural: { width: natural, height },
    max: { width: max, height: content.masterOnly && form !== 'strips' ? height : Math.max(height, highest) },
  }
}

/** 只剩總輸出才可以縮成一行。 */
export const formsOf = (content: Content): Group['forms'] => ({
  strips: sizesOf('strips', content),
  rows: sizesOf('rows', content),
  ...(content.masterOnly && { line: sizesOf('line', content) }),
})
