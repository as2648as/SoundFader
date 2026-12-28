export const HEIGHT_RANGE = { vertical: [80, 600], horizontal: [46, 110] } as const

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
