/** 卡片內各推桿的寬度與間距，和 ChannelStrip 的 flex-basis 一致。 */
const STRIP_GAP = 6
const STRIP_WIDTH = { text: 84, icon: 76, master: 100 }
const CARD_EXTRA = 18

/** 橫向的卡片至少要這麼寬，推桿才好操作。 */
const ROW_CARD_WIDTH = 290

export const HEIGHT_RANGE = { vertical: [80, 600], horizontal: [46, 110] } as const

export interface StripKind {
  isMaster: boolean
  iconOnly: boolean
}

/** 總覽每張卡片的最小寬度：直向依推桿最多的那一組，各卡片才會等寬。 */
export function cardWidth(groups: readonly (readonly StripKind[])[], direction: 'vertical' | 'horizontal'): number {
  if (direction === 'horizontal') return ROW_CARD_WIDTH
  const widths = groups.map((strips) =>
    strips.reduce(
      (width, { isMaster, iconOnly }) =>
        width + STRIP_GAP + (isMaster ? STRIP_WIDTH.master : iconOnly ? STRIP_WIDTH.icon : STRIP_WIDTH.text),
      CARD_EXTRA,
    ),
  )
  return Math.max(0, ...widths)
}

/**
 * 橫向自動高度：把剩下的空間平均分給每一列，但有上限，群組才不會一直擴張。
 * `groups` 是每組的上緣位置與列數；同一排的卡片共用高度，所以只算最多的那組。
 */
export function extraRowHeight(
  freeHeight: number,
  groups: readonly { top: number; rows: number }[],
  single: boolean,
): number {
  const lines = new Map<number, number>()
  for (const { top, rows } of groups) lines.set(top, Math.max(lines.get(top) ?? 0, rows))
  const total = [...lines.values()].reduce((sum, rows) => sum + rows, 0)
  if (total === 0) return 0
  return Math.max(0, Math.min(single ? 28 : 16, Math.floor(freeHeight / total)))
}
