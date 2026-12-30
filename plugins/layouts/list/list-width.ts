/** 清單的寬度。`icons` 是只留圖示加小字的寬度，也是最窄的寬度；範圍和控制接口檢查的相同。 */
export const LIST_WIDTH = { icons: 64, max: 320, initial: 190 } as const
/** 比這個窄就放不下名稱，改成只留圖示。 */
const NARROWEST_NAMES = 110
const LARGEST_SHARE = 0.4
/** 內容區至少要留的寬度。 */
const NARROWEST_CONTENT = 360

/** 清單實際的寬度：設定的寬度放不下時縮小，但不改變設定。 */
export function listWidth(wanted: number, panelWidth: number): number {
  const width = Math.min(wanted, LIST_WIDTH.max, Math.floor(panelWidth * LARGEST_SHARE))
  return width < NARROWEST_NAMES || panelWidth - width < NARROWEST_CONTENT ? LIST_WIDTH.icons : width
}

/** 用鍵盤調整後的寬度；跳過放不下名稱、看起來沒有變化的範圍。 */
export function stepListWidth(width: number, by: number): number {
  const next = Math.min(LIST_WIDTH.max, width + by)
  if (next >= NARROWEST_NAMES) return next
  return by > 0 ? NARROWEST_NAMES : LIST_WIDTH.icons
}
