/** 總覽的群組用各種呈現方式需要多大：把每支推桿的樣式需要的大小加上間距與標題。高度先估計，畫面量到後再換成實際的。 */
import type { Form, Group, Sizes } from '../layout-plugins/api.ts'
import type { Shape, SizeRange } from '../style-plugins/api.ts'
import { barSize } from '../style-plugins/kit/bar-size.ts'

/** 一支推桿在各種情況需要多大。 */
export type StripSize = (situation: Pick<Shape, 'horizontal' | 'place' | 'fixed'>) => SizeRange

export interface Content {
  /** 目前顯示的推桿。 */
  strips: readonly StripSize[]
  /** 折疊後只剩總輸出。 */
  masterOnly: boolean
  /** 使用者固定的推桿高度；null 是自動。 */
  fixed: { vertical: number | null; horizontal: number | null }
}

/** 群組的外框與內距，以及直向推桿之間的間距。 */
const EDGES = { usual: 18, least: 16 }
const GAP = 6
/** 群組的標題與內距佔用的高度；折疊後和總輸出靠得比較近。 */
const TITLE = { strips: 54, rows: 48, folded: 44, line: 46 }
/** 群組標題本身需要的寬度，以及再寬只是多出空白的寬度。 */
const WIDTHS: Record<Form, { min: number; natural: number }> = {
  strips: { min: 110, natural: 142 },
  rows: { min: 150, natural: 340 },
  line: { min: 200, natural: 230 },
}
const FOLDED_MIN = 84
const WIDEST = 560
const WIDEST_STRIPS = 1.45
/** 再高只是多出空白；橫向是每一列。 */
const HIGHEST = 560
const HIGHEST_ROW = 76
/** 橫向放不下時在群組裡捲動，至少看得到這麼高的一列。 */
const LEAST_ROW = 46

const most = (values: number[]) => Math.max(0, ...values)
const sum = (values: number[]) => values.reduce((total, value) => total + value, 0)

/** 群組裡沒有推桿時，留一支直條的位置。 */
const EMPTY: StripSize = (situation) => barSize({ ...situation, master: true, iconOnly: false })

export function sizesOf(form: Form, { strips, masterOnly, fixed }: Content, measured?: number): Sizes {
  const horizontal = form !== 'strips'
  const place = !masterOnly ? 'group' : form === 'line' ? 'line' : 'folded'
  const sizeAt = (fixed: number | null) =>
    (strips.length > 0 || (form === 'rows' && !masterOnly) ? strips : [EMPTY]).map((size) => size({ horizontal, place, fixed }))
  const sizes = sizeAt(horizontal ? fixed.horizontal : fixed.vertical)
  const [widths, heights] = [0, 1].map((side) => sizes.map(({ natural }) => natural[side]))
  const [leastWidths, leastHeights] = [0, 1].map((side) => sizes.map(({ min }) => min[side]))

  const wanted = WIDTHS[form]
  const leastWidth = Math.max(form === 'strips' && masterOnly ? FOLDED_MIN : wanted.min, EDGES.least + most(leastWidths))
  // 直向並排，橫向一支一列
  const width =
    form === 'strips' && !masterOnly
      ? EDGES.usual + sum(widths.map((one) => one + GAP))
      : EDGES.usual + most(widths)
  const natural = { width: form === 'line' ? wanted.natural : Math.max(wanted.natural, width), height: 0 }

  if (form === 'strips') {
    natural.height = measured ?? TITLE.strips + most(heights)
    const isStretchy = sizeAt(null).some(({ min, natural }) => min[1] < natural[1])
    return {
      min: { width: leastWidth, height: natural.height - (most(heights) - most(leastHeights)) },
      natural,
      max: { width: natural.width * WIDEST_STRIPS, height: isStretchy ? Math.max(natural.height, HIGHEST) : natural.height },
    }
  }
  natural.height = measured ?? TITLE[masterOnly ? (form === 'line' ? 'line' : 'folded') : 'rows'] + sum(heights)
  return {
    min: {
      width: leastWidth,
      height: masterOnly ? natural.height : Math.min(natural.height, TITLE.rows + Math.max(LEAST_ROW, most(leastHeights))),
    },
    natural,
    max: {
      width: Math.max(WIDEST, natural.width),
      height: masterOnly ? natural.height : Math.max(natural.height, TITLE.rows + HIGHEST_ROW * strips.length),
    },
  }
}

/** 只剩總輸出才可以縮成一行。 */
export const formsOf = (content: Content): Group['forms'] => ({
  strips: sizesOf('strips', content),
  rows: sizesOf('rows', content),
  ...(content.masterOnly && { line: sizesOf('line', content) }),
})
