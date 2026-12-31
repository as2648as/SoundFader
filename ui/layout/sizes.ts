/** 使用者可以拖曳調整的大小。最小就是預設，範圍和核心檢查的相同。 */
export const SIZES = {
  /** 側欄的寬度。 */
  sidebar: { min: 250, max: 600 },
  /** 自訂按鈕區每一列的高度。 */
  padRow: { min: 42, max: 120 },
} as const

export type SizeName = keyof typeof SIZES

/** 側欄旁邊至少留多寬；和側欄改放底部的寬度 (640) 銜接。 */
const BESIDE_SIDEBAR = 390
/** 按鈕以外至少留多高：推桿區、間距與按鈕區的標題。 */
const ABOVE_PADS = 330
const ROW_GAP = 8

/** 側欄實際寬度的 CSS，放不下時縮小。`cqw` 依使用它的主畫面計算。 */
export const sidebarWidth = (wanted: number) =>
  `max(${SIZES.sidebar.min}px, min(${wanted}px, 100cqw - ${BESIDE_SIDEBAR}px))`

/** 每一列實際的高度，放不下時縮小。`rows` 是有按鈕的列數，編輯時多的一列不算，兩邊才會一樣高。 */
export function padRowHeight(wanted: number, rows: number, height: number): number {
  const count = Math.max(1, rows)
  const room = Math.floor((height - ABOVE_PADS - (count - 1) * ROW_GAP) / count)
  return Math.max(SIZES.padRow.min, Math.min(wanted, room))
}
