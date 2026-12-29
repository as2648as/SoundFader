/** 浮動選單和視窗邊緣至少留的距離。 */
const MARGIN = 8
const PAD_MENU = { minWidth: 190, gap: 6, topMargin: 52 }

export interface Size {
  width: number
  height: number
}

interface Box extends Size {
  left: number
  top: number
}

/** 選單從指定位置展開，放不下時往回移，不超出視窗。 */
export function placeMenu(x: number, y: number, menu: Size, panel: Size) {
  const within = (at: number, size: number, limit: number) => Math.max(MARGIN, Math.min(at, limit - size - MARGIN))
  return { left: within(x, menu.width, panel.width), top: within(y, menu.height, panel.height) }
}

/** 按鈕的選單開在按鈕上方，和按鈕等寬；太窄時加寬，太高時捲動。 */
export function placePadMenu(pad: Box, panel: Size) {
  const width = Math.min(Math.max(pad.width, PAD_MENU.minWidth), panel.width - MARGIN * 2)
  return {
    width,
    left: Math.min(Math.max(MARGIN, pad.left), panel.width - width - MARGIN),
    bottom: panel.height - pad.top + PAD_MENU.gap,
    maxHeight: pad.top - PAD_MENU.topMargin,
  }
}

const GAP = 10

/** 開在按鈕上方，上方空間較小又放不下時改到下方；不超出視窗。 */
export function placeBeside(button: Box, popup: Size, panel: Size) {
  const above = button.top - GAP - popup.height
  const below = button.top + button.height + GAP
  const isAbove = above >= MARGIN || button.top >= panel.height - button.top - button.height
  return placeMenu(button.left, isAbove ? above : below, popup, panel)
}
