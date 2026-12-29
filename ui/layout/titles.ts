/** 橫向推桿短於這個長度就難以操作，改成只顯示圖示來讓出空間。 */
const SHORTEST_ROW_FADER = 110

export interface TitleSize {
  hasIcon: boolean
  textWidth: number
}

/** 橫向的名稱欄寬度：依最長的名稱，超過上限以省略號表示。 */
export function titleColumnWidth(titles: readonly TitleSize[], single: boolean): number {
  const limit = (single ? 96 : 70) + (titles.some((title) => title.hasIcon) ? 23 : 0)
  const widths = titles.map(({ hasIcon, textWidth }) => (hasIcon ? 18 : 0) + (hasIcon && textWidth ? 5 : 0) + textWidth)
  return Math.min(limit, Math.max(0, ...widths) + 1)
}

export type TitleSpace =
  | { layout: 'strips'; strips: { width: number; truncated: boolean }[] }
  /** `faderWidth` 是拖曳的行程；長度和寬度無關時是 Infinity。 */
  | { layout: 'rows'; oneLine: boolean; faderWidth: number; rowWidth: number; truncated: boolean }

/** 空間不足時，只有各不相同且不是通用回退圖示才改成只顯示圖示。 */
export function showIconsOnly(space: TitleSpace, iconKeys?: readonly string[], hasDefaultIcon = false): boolean {
  const crowded =
    space.layout === 'strips'
      ? space.strips.some(({ width, truncated }) => width < 72 && truncated)
      : (space.oneLine && space.faderWidth < SHORTEST_ROW_FADER) || (space.truncated && space.rowWidth < 200)
  return crowded && !hasDefaultIcon && (iconKeys === undefined || iconKeys.length < 2 || new Set(iconKeys).size === iconKeys.length)
}
