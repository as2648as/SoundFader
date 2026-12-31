const COLUMNS = 8
export const MAX_ROWS = 4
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

export const clampSize = (width: number, height: number) => ({
  width: Math.min(COLUMNS, Math.max(1, width)),
  height: Math.min(MAX_ROWS, Math.max(1, height)),
})

/** 沒有按鈕的格子，用來新增。 */
export function freeCells(pads: readonly PlacedPad[], rows: number): { x: number; y: number }[] {
  return Array.from({ length: rows * COLUMNS }, (_, index) => ({
    x: index % COLUMNS,
    y: Math.floor(index / COLUMNS),
  })).filter(({ x, y }) => isFree({ x, y, w: 1, h: 1 }, pads, rows))
}

/** 滑鼠移動的距離換成幾格。`gap` 是欄與欄的間距。 */
export const cellsMoved = (dx: number, dy: number, gridWidth: number, gap: number, rowHeight: number) => ({
  columns: Math.round(dx / ((gridWidth + gap) / COLUMNS)),
  rows: Math.round(dy / (rowHeight + ROW_GAP)),
})

/** 移動時把整顆按鈕留在格線內。 */
export const insideGrid = (area: Area, rows: number) => ({
  x: Math.min(COLUMNS - area.w, Math.max(0, area.x)),
  y: Math.min(rows - area.h, Math.max(0, area.y)),
})

export const usedRows = (pads: readonly Area[]) => Math.max(0, ...pads.map((pad) => pad.y + pad.h))

/** 編輯時多留一列空格，才有地方放新的按鈕；視窗太矮時由主畫面捲動。 */
export const editorRows = (pads: readonly Area[]) => Math.min(MAX_ROWS, usedRows(pads) + 1)

export function isFree(area: Area, pads: readonly PlacedPad[], rows: number, ignored: readonly string[] = []): boolean {
  const inside =
    area.x >= 0 && area.y >= 0 && area.w > 0 && area.h > 0 && area.x + area.w <= COLUMNS && area.y + area.h <= rows
  return inside && !pads.some((pad) => !ignored.includes(pad.id) && overlaps(area, pad))
}

/** 同樣大小的下一個空位：從它的後面往右、往下找，到底再從頭開始。沒有時是 null。 */
export function nextFree(area: Area, pads: readonly PlacedPad[]): Area | null {
  const start = area.y * COLUMNS + area.x
  const cells = COLUMNS * MAX_ROWS
  for (let step = 1; step < cells; step++) {
    const at = (start + step) % cells
    const next = { x: at % COLUMNS, y: Math.floor(at / COLUMNS), w: area.w, h: area.h }
    if (isFree(next, pads, MAX_ROWS)) return next
  }
  return null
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
    if (isFree(resized, pads, MAX_ROWS, [id]) && (!shrinks || fitsText(w, h))) return resized
  }
  return null
}

export const DEFAULT_PAD_COLOR = '#202838'

const DARK_TEXT = '#10151f'
const LIGHT_TEXT = '#eef2f9'

/** 沒有指定文字顏色時，依按鈕的亮度選深色或淺色。 */
export function padTextColor(color: string | null, background: string | null): string {
  if (color) return color
  const [r, g, b] = [1, 3, 5].map((start) => parseInt((background ?? DEFAULT_PAD_COLOR).slice(start, start + 2), 16))
  return r * 0.299 + g * 0.587 + b * 0.114 > 140 ? DARK_TEXT : LIGHT_TEXT
}

/** 從設定的字級往下找第一個放得下的；都放不下時回傳最小值。 */
export function shownFontSize(configured: number, overflows: (size: number) => boolean): number {
  let size = configured
  while (size > SMALLEST_SHOWN_FONT && overflows(size)) size--
  return size
}
