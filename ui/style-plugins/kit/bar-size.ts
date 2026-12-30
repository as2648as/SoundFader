import type { Shape, SizeRange } from '../api.ts'

/** 推桿能操作的長度，不論直向或橫向最短都是這樣；再短就捲動。 */
export const SHORTEST_FADER = 110

/** 直向時，操作區以外的高度，以及操作區通常的高度。 */
const OTHERS = 134
const USUAL_FADER = 150

/** 直向的寬度：[總輸出, 名稱, 只有圖示, 總輸出最窄, 其他最窄]。 */
const WIDTHS = { single: [124, 108, 92, 60, 60], group: [100, 84, 76, 68, 54], folded: [124, 124, 124, 68, 68] } as const
/** 橫向每一列的高度與最窄的寬度；總輸出比較高。 */
const ROWS = { single: 56, group: 46, folded: 40, line: 32 }
const ROW_WIDTHS = { single: 240, group: 132, folded: 132, line: 132 }
const MASTER_ROW = 10

/** 橫向的一列除了名稱與操作區需要的寬度：框線、內距、間距、數值與按鈕，和 plugins/styles/bar/Row.svelte 相同。 */
const rowOthers = ({ place, soloSpace }: Shape) => {
  if (place === 'single') return 2 + 24 + 36 + 50 + (soloSpace ? 76 : 40)
  if (place === 'group') return 2 + 12 + 18 + 38 + (soloSpace ? 58 : 32)
  return 2 + 4 + 12 + 38 + 40
}

/** 名稱、推桿、數值與按鈕都沒有收起時，橫向的一列需要的寬度。 */
export const rowWidth = (shape: Shape): number =>
  rowOthers(shape) + SHORTEST_FADER + (shape.place === 'single' || shape.place === 'group' ? shape.titleWidth : 0)

/** 直條的大小。內建的三種與主程式的備用樣式都一樣，互相切換時版面不會改變。 */
export function barSize(shape: Shape): SizeRange {
  const { master, horizontal, place, iconOnly, fixed } = shape
  const isFolded = place === 'folded' || place === 'line'
  if (horizontal) {
    const height = (isFolded ? null : fixed) ?? ROWS[place]
    return { min: [ROW_WIDTHS[place], ROWS[place]], natural: [rowWidth(shape), height + (master && !isFolded ? MASTER_ROW : 0)] }
  }
  const [masterWidth, text, icon, masterLeast, least] = WIDTHS[place === 'line' ? 'folded' : place]
  return {
    min: [master ? masterLeast : least, OTHERS + (fixed ?? SHORTEST_FADER)],
    natural: [master ? masterWidth : iconOnly ? icon : text, OTHERS + (fixed ?? USUAL_FADER)],
  }
}
