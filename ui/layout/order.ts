export interface Sortable {
  id: string
  /** 鎖定在第幾格；沒有鎖定時是 null。 */
  lockedSlot: number | null
}

/** 鎖定的項目固定在自己的格子，其他項目依序繞過它。 */
export function arrange<T extends Sortable>(items: readonly T[]): T[] {
  const result = items.filter((item) => item.lockedSlot === null)
  const locked = items.filter((item) => item.lockedSlot !== null).sort((a, b) => a.lockedSlot! - b.lockedSlot!)
  for (const item of locked) result.splice(Math.min(item.lockedSlot!, result.length), 0, item)
  return result
}

/** 把 `ids` 依序放回它們原本占用的位置，沒列出的不動；和核心的規則相同。 */
export function rearrange(order: readonly string[], ids: readonly string[]): string[] {
  const next = ids.values()
  return order.map((id) => (ids.includes(id) ? next.next().value! : id))
}

/** 把一個項目移到另一個沒鎖定的項目前面；`beforeId` 是 null 時移到最後。 */
export function moveItem<T extends Sortable>(items: readonly T[], id: string, beforeId: string | null): T[] {
  const moving = items.find((item) => item.id === id)
  if (!moving || moving.lockedSlot !== null || beforeId === id) return arrange(items)
  const rest = items.filter((item) => item !== moving)
  const index = beforeId === null ? rest.length : rest.findIndex((item) => item.id === beforeId)
  rest.splice(index < 0 ? rest.length : index, 0, moving)
  return arrange(rest)
}
