const COLUMNS = 8
const MAX_ROWS = 4
const ROW_HEIGHT = 42
const ROW_GAP = 8

/** 視窗太窄時，顯示的字最小縮到這裡；設定值不變。 */
const SMALLEST_SHOWN_FONT = 9

export interface Area {
  x: number
  y: number
  w: number
  h: number
}

export interface PlacedPad extends Area {
  id: string
}

export const overlaps = (a: Area, b: Area) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h

export const usedRows = (pads: readonly Area[]) => Math.max(0, ...pads.map((pad) => pad.y + pad.h))

/** 依面板高度決定最多幾列。`reserved` 是推桿區、外框與標題列至少要留的高度。 */
export function maxRows(panelHeight: number, reserved: number, pads: readonly Area[]): number {
  const fitting = Math.floor((panelHeight - reserved) / (ROW_HEIGHT + ROW_GAP))
  return Math.min(MAX_ROWS, Math.max(1, usedRows(pads), fitting))
}

export function isFree(area: Area, pads: readonly PlacedPad[], rows: number, ignored: readonly string[] = []): boolean {
  const inside =
    area.x >= 0 && area.y >= 0 && area.w > 0 && area.h > 0 && area.x + area.w <= COLUMNS && area.y + area.h <= rows
  return inside && !pads.some((pad) => !ignored.includes(pad.id) && overlaps(area, pad))
}

/** 移動按鈕：空格就放下，剛好壓到一顆且換得過去就對調，否則回傳 null。回傳要改變位置的按鈕。 */
export function movePad(
  id: string,
  x: number,
  y: number,
  pads: readonly PlacedPad[],
  rows: number,
): PlacedPad[] | null {
  const pad = pads.find((p) => p.id === id)
  if (!pad) return null
  const target = { ...pad, x, y }
  if (isFree(target, pads, rows, [id])) return [target]

  const covered = pads.find((p) => p.id !== id && overlaps(target, p))
  if (!covered) return null
  const swapped = { ...covered, x: pad.x, y: pad.y }
  const ignored = [id, swapped.id]
  const possible =
    isFree(target, pads, rows, ignored) && isFree(swapped, pads, rows, ignored) && !overlaps(target, swapped)
  return possible ? [target, swapped] : null
}

/** 調整大小時，找出最接近期望值又放得下的大小。`fitsText` 只在縮小時詢問。 */
export function resizePad(
  id: string,
  width: number,
  height: number,
  pads: readonly PlacedPad[],
  rows: number,
  fitsText: (w: number, h: number) => boolean,
): PlacedPad | null {
  const pad = pads.find((p) => p.id === id)
  if (!pad) return null
  const sizes: { w: number; h: number; distance: number }[] = []
  for (let w = 1; w <= COLUMNS; w++) {
    for (let h = 1; h <= MAX_ROWS; h++) sizes.push({ w, h, distance: Math.abs(w - width) + Math.abs(h - height) })
  }
  sizes.sort((a, b) => a.distance - b.distance)
  for (const { w, h } of sizes) {
    const resized = { ...pad, w, h }
    const shrinks = w < pad.w || h < pad.h
    if (isFree(resized, pads, rows, [id]) && (!shrinks || fitsText(w, h))) return resized
  }
  return null
}

/** 從設定的字級往下找第一個放得下的；都放不下時回傳最小值。 */
export function shownFontSize(configured: number, overflows: (size: number) => boolean): number {
  let size = configured
  while (size > SMALLEST_SHOWN_FONT && overflows(size)) size--
  return size
}
