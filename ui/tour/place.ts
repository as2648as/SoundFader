/** 教學卡片與外框的位置；座標都相對於面板的左上角。 */

export interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

export interface Area {
  width: number
  height: number
  /** 標題列的高度；教學不能蓋住它。 */
  header: number
}

/** 外框和目標、卡片和目標、卡片和視窗邊緣的距離。 */
const RING_GAP = 4
const CARD_GAP = 10
const EDGE = 8
const CARD_WIDTH = 300
/** 比這個窄就不放在旁邊。 */
const MIN_CARD_WIDTH = 230

/** 看得到的部分；完全看不到時是 null。 */
export function clip(box: Box, by: Box): Box | null {
  const left = Math.max(box.left, by.left)
  const top = Math.max(box.top, by.top)
  const right = Math.min(box.right, by.right)
  const bottom = Math.min(box.bottom, by.bottom)
  return right > left && bottom > top ? { left, top, right, bottom } : null
}

/** 圈住全部目標的外框。 */
export const ringAround = (boxes: Box[], { width, height, header }: Area): Box => ({
  left: Math.max(2, Math.min(...boxes.map((box) => box.left)) - RING_GAP),
  top: Math.max(header + 2, Math.min(...boxes.map((box) => box.top)) - RING_GAP),
  right: Math.min(width - 2, Math.max(...boxes.map((box) => box.right)) + RING_GAP),
  bottom: Math.min(height - 2, Math.max(...boxes.map((box) => box.bottom)) + RING_GAP),
})

/** 目標很高時卡片只能放旁邊；空間差一點就縮窄。 */
export function cardWidth(ring: Box, { width, height }: Area): number {
  const usual = Math.min(CARD_WIDTH, width - EDGE * 2)
  const beside = Math.max(width - ring.right, ring.left) - CARD_GAP - EDGE
  const isTall = ring.bottom - ring.top > height / 3
  return isTall && beside >= MIN_CARD_WIDTH ? Math.min(usual, beside) : usual
}

/** 依序試右、左、上、下，選第一個放得下的；都放不下就靠離目標最遠的一側。 */
export function placeCard(ring: Box, card: { width: number; height: number }, { width, height, header }: Area) {
  const right = width - card.width - EDGE
  const bottom = height - card.height - EDGE
  const x = (left: number) => Math.max(EDGE, Math.min(right, left))
  const y = (top: number) => Math.max(header + EDGE, Math.min(bottom, top))
  const middle = x((ring.left + ring.right - card.width) / 2)
  if (ring.right + CARD_GAP <= right) return { left: ring.right + CARD_GAP, top: y(ring.top) }
  if (ring.left - CARD_GAP - card.width >= EDGE) return { left: ring.left - CARD_GAP - card.width, top: y(ring.top) }
  if (ring.top - CARD_GAP - card.height >= header + EDGE) return { left: middle, top: ring.top - CARD_GAP - card.height }
  if (ring.bottom + CARD_GAP <= bottom) return { left: middle, top: ring.bottom + CARD_GAP }
  return {
    left: width - ring.right > ring.left ? right : EDGE,
    top: (ring.top + ring.bottom) / 2 > height / 2 ? header + EDGE : bottom,
  }
}
