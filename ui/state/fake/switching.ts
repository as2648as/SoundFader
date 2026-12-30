/** 切換排法或樣式時的沿用與恢復，和 crates/sf-api/src/settings.rs 的 `switch` 相同。 */
import type { Option, OptionValue } from '../../layout-plugins/api.ts'
import { accepts } from '../../layout/arranging.ts'

type Saved = Record<string, Record<string, OptionValue>>

/** `optionsOf` 是目前載入的宣告；沒有載入時是 undefined。 */
export function switchOptions(saved: Saved, from: string, to: string | undefined, optionsOf: (id: string) => readonly Option[] | undefined) {
  if (to === undefined || to === from) return
  const before = (saved[from] ??= {})
  const wanted = optionsOf(to)
  if (to in saved || !wanted) return
  const known = optionsOf(from)
  const shown = (id: string) => {
    if (!known) return before[id]
    const option = known.find((one) => one.id === id)
    return option && (id in before && accepts(option, before[id]) ? before[id] : option.default)
  }
  const taken = wanted.map((option) => [option, shown(option.id)] as const)
  saved[to] = Object.fromEntries(
    taken.flatMap(([option, value]) => (value !== undefined && accepts(option, value) && value !== option.default ? [[option.id, value]] : [])),
  )
}
