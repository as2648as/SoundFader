/** 清單存的內容：同時顯示哪些輸出，以及收合了哪幾段。內容可能來自別的版本或被改過，所以每個欄位都要檢查。 */
import type { Json } from '../../../ui/layout-plugins/api.ts'

const VERSION = 1

export interface Saved {
  /** 同時顯示的輸出；只看一個時是空的，看哪一個由主程式記住。 */
  open: readonly string[]
  /** 收合的段落，以插件的識別碼表示。 */
  folded: readonly string[]
}

const texts = (value: unknown): string[] =>
  Array.isArray(value) ? [...new Set(value.filter((one): one is string => typeof one === 'string'))] : []

export function readSaved(data: Json): Saved {
  const fields = (typeof data === 'object' && data !== null && !Array.isArray(data) ? data : {}) as Record<string, unknown>
  if (fields.version !== VERSION) return { open: [], folded: [] }
  return { open: texts(fields.open), folded: texts(fields.folded) }
}

export const writeSaved = ({ open, folded }: Saved): Json =>
  open.length === 0 && folded.length === 0 ? null : { version: VERSION, open: [...open], folded: [...folded] }

/** 主畫面要顯示哪些輸出，依清單的順序。目前選到的不在同時顯示的裡面時，只看選到的那一個。 */
export function shownIn(groups: readonly { id: string }[], selected: string | null, { open }: Saved): string[] {
  if (selected === null) return []
  if (!open.includes(selected)) return [selected]
  return groups.map(({ id }) => id).filter((id) => open.includes(id))
}

/** 同時顯示的加上或拿掉一個；只剩一個時不必再記。`selected` 是之後選到的。 */
export function toggled(shown: readonly string[], selected: string, id: string): { open: string[]; selected: string } {
  if (!shown.includes(id)) return { open: [...shown, id], selected }
  const open = shown.filter((other) => other !== id)
  if (open.length === 0) return { open: [], selected }
  return { open: open.length > 1 ? open : [], selected: id === selected ? open[0] : selected }
}
