/** 總覽的群組用各種呈現方式需要多大：把每支推桿的樣式需要的大小加上間距與標題。高度先估計，畫面量到後再換成實際的。 */
import type { Form, Group, Sizes } from '../layout-plugins/api.ts'
import type { Shape, SizeRange } from '../style-plugins/api.ts'
import { barSize } from '../style-plugins/kit/bar-size.ts'

/** 一支推桿在各種情況需要多大。`width` 是使用者固定的直向推桿寬度，null 是自動。 */
export type StripSize = (situation: Pick<Shape, 'horizontal' | 'place' | 'fixed'> & { width: number | null }) => SizeRange

export interface Content {
  /** 目前顯示的推桿。 */
  strips: readonly StripSize[]
  /** 折疊後只剩總輸出。 */
  masterOnly: boolean
  /** 群組標題完整顯示需要的寬度。 */
  titleWidth: number
  /** 使用者固定的推桿高度，以及直向推桿的寬度；null 是自動。 */
  fixed: { vertical: number | null; horizontal: number | null; width: number | null }
}

/** 群組的外框與內距，以及直向推桿之間的間距。 */
const EDGES = { usual: 18, least: 16 }
const GAP = 6
/** 群組的標題與內距佔用的高度；折疊後和總輸出靠得比較近。 */
const TITLE = { strips: 54, rows: 48, folded: 44, line: 46 }
/** 再窄連標題都看不清楚。 */
const NARROWEST: Record<Form, number> = { strips: 110, rows: 150, line: 200 }
const FOLDED_MIN = 84
/** 側欄的一行，每個群組都一樣寬才會對齊。 */
const LINE_WIDTH = 230
/** 推桿越長越好微調，所以寬度沒有上限；內容要能轉成 JSON，用很大的數字表示。 */
const UNLIMITED = 100_000
/** 再高只是多出空白；橫向是每一列。 */
const HIGHEST = 560
const HIGHEST_ROW = 76
/** 橫向放不下時在群組裡捲動，至少看得到這麼高的一列。 */
const LEAST_ROW = 46

/** 直向的推桿縮到通常寬度的這麼多，名稱、數值與按鈕仍然看得清楚。 */
const SNUG = 5 / 7

const most = (values: number[]) => Math.max(0, ...values)
const sum = (values: number[]) => values.reduce((total, value) => total + value, 0)

/**
 * 樣式需要的大小，套用使用者固定的寬度：總輸出維持樣式原本比一般推桿多出來的寬度，
 * 只顯示圖示的用相同的寬度，都不會比樣式的最窄還窄。橫向一律填滿，不受影響。
 */
export function stripSize(size: (shape: Shape) => SizeRange, shape: Shape, width: number | null): SizeRange {
  const { min, natural } = size(shape)
  if (width === null || shape.horizontal) return { min, natural }
  const usualWidth = (master: boolean) => size({ ...shape, master, iconOnly: false }).natural[0]
  const extra = shape.master ? usualWidth(true) - usualWidth(false) : 0
  return { min, natural: [Math.max(min[0], width + extra), natural[1]] }
}

/** 群組裡沒有推桿時，留一支直條的位置。 */
const EMPTY: StripSize = ({ width, ...situation }) =>
  stripSize(barSize, { ...situation, master: true, iconOnly: false, titleWidth: 0, soloSpace: false }, width)

export function sizesOf(form: Form, { strips, masterOnly, titleWidth, fixed }: Content, measured?: number): Sizes {
  const horizontal = form !== 'strips'
  const fixedWidth = fixed.width
  const place = !masterOnly ? 'group' : form === 'line' ? 'line' : 'folded'
  const sizeAt = (fixed: number | null) =>
    (strips.length > 0 || (form === 'rows' && !masterOnly) ? strips : [EMPTY]).map((size) => size({ horizontal, place, fixed, width: fixedWidth }))
  const sizes = sizeAt(horizontal ? fixed.horizontal : fixed.vertical)
  const [widths, heights] = [0, 1].map((side) => sizes.map(({ natural }) => natural[side]))
  const [leastWidths, leastHeights] = [0, 1].map((side) => sizes.map(({ min }) => min[side]))

  const leastWidth = Math.max(form === 'strips' && masterOnly ? FOLDED_MIN : NARROWEST[form], EDGES.least + most(leastWidths))
  // 直向並排，橫向一支一列
  const widthFor = (widths: number[]) => {
    const all = form === 'strips' && !masterOnly ? sum(widths.map((one) => one + GAP)) : most(widths)
    return form === 'line' ? LINE_WIDTH : Math.max(leastWidth, EDGES.usual + titleWidth, EDGES.usual + all)
  }
  const natural = { width: widthFor(widths), height: 0 }

  if (form === 'strips') {
    // 使用者固定寬度時，不為了少一列而縮窄
    const snugWidths = sizes.map(({ min, natural }) => (fixedWidth === null ? Math.max(min[0], Math.round(natural[0] * SNUG)) : natural[0]))
    natural.height = measured ?? TITLE.strips + most(heights)
    const isStretchy = sizeAt(null).some(({ min, natural }) => min[1] < natural[1])
    return {
      min: { width: leastWidth, height: natural.height - (most(heights) - most(leastHeights)) },
      natural,
      snug: widthFor(snugWidths),
      max: { width: UNLIMITED, height: isStretchy ? Math.max(natural.height, HIGHEST) : natural.height },
    }
  }
  natural.height = measured ?? TITLE[masterOnly ? (form === 'line' ? 'line' : 'folded') : 'rows'] + sum(heights)
  return {
    min: {
      width: leastWidth,
      height: masterOnly ? natural.height : Math.min(natural.height, TITLE.rows + Math.max(LEAST_ROW, most(leastHeights))),
    },
    natural,
    snug: natural.width,
    max: {
      width: UNLIMITED,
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
