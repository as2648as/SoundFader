import type { Shape, SizeRange } from '../api.ts'

/** 直向時，操作區以外的高度，以及操作區通常與最矮的高度。單一輸出的空間比較大。 */
const OTHERS = 134
const FADER = { usual: 150, least: 56, single: 100 }

/** 直向的寬度：[總輸出, 名稱, 只有圖示, 總輸出最窄, 其他最窄]。 */
const WIDTHS = { single: [124, 108, 92, 72, 58], group: [100, 84, 76, 68, 54], folded: [124, 124, 124, 68, 68] } as const
/** 橫向每一列的高度與最窄的寬度；總輸出比較高。 */
const ROWS = { single: 56, group: 46, folded: 40, line: 32 }
const ROW_WIDTHS = { single: 240, group: 132, folded: 132, line: 132 }
const MASTER_ROW = 10

/** 直條的大小。內建的三種與主程式的備用樣式都一樣，互相切換時版面不會改變。 */
export function barSize({ master, horizontal, place, iconOnly, fixed }: Shape): SizeRange {
  const isFolded = place === 'folded' || place === 'line'
  if (horizontal) {
    const height = (isFolded ? null : fixed) ?? ROWS[place]
    return { min: [ROW_WIDTHS[place], ROWS[place]], natural: [322, height + (master && !isFolded ? MASTER_ROW : 0)] }
  }
  const [masterWidth, text, icon, masterLeast, least] = WIDTHS[place === 'line' ? 'folded' : place]
  return {
    min: [master ? masterLeast : least, OTHERS + (fixed ?? FADER[place === 'single' ? 'single' : 'least'])],
    natural: [master ? masterWidth : iconOnly ? icon : text, OTHERS + (fixed ?? FADER.usual)],
  }
}
