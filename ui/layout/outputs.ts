/** 單一輸出切換輸出的擺法：上方分頁、旁邊的清單，或窄視窗的選擇列。 */
export type Placement = 'tabs' | 'list' | 'picker'

/** 自動時，面板到這個寬度才放得下清單。 */
const LIST_FROM = 820

/** `icons` 是只留圖示加小字的寬度，也是最窄的寬度；範圍和控制接口檢查的相同。 */
export const LIST_WIDTH = { icons: 64, max: 320, initial: 190 } as const
/** 比這個窄就放不下名稱，改成只留圖示。 */
const NARROWEST_NAMES = 110
const LARGEST_SHARE = 0.4
/** 內容區至少要留的寬度。 */
const NARROWEST_CONTENT = 360

export function placementFor(position: 'auto' | 'top' | 'left' | 'right', panelWidth: number): Placement {
  if (position === 'auto') return panelWidth >= LIST_FROM ? 'list' : 'picker'
  return position === 'top' ? 'tabs' : 'list'
}

/** 清單實際的寬度：設定的寬度放不下時縮小，但不改變設定。 */
export function listWidth(wanted: number, panelWidth: number): number {
  const width = Math.min(wanted, LIST_WIDTH.max, Math.floor(panelWidth * LARGEST_SHARE))
  return width < NARROWEST_NAMES || panelWidth - width < NARROWEST_CONTENT ? LIST_WIDTH.icons : width
}

/** 用鍵盤調整後的寬度；跳過放不下名稱、看起來沒有變化的範圍。 */
export function stepListWidth(width: number, by: number): number {
  const next = Math.min(LIST_WIDTH.max, width + by)
  if (next >= NARROWEST_NAMES) return next
  return by > 0 ? NARROWEST_NAMES : LIST_WIDTH.icons
}

export interface Section<T> {
  id: string
  name: string
  outputs: T[]
}

/** 依提供輸出的插件分段。 */
export function sectionsOf<T extends { source: { id: string; name: string } }>(outputs: readonly T[]): Section<T>[] {
  const sections = new Map<string, Section<T>>()
  for (const output of outputs) {
    const { id, name } = output.source
    const section = sections.get(id)
    if (section) section.outputs.push(output)
    else sections.set(id, { id, name, outputs: [output] })
  }
  return [...sections.values()]
}

/** 省略結尾括號內的文字；裝置名稱的括號裡可能還有括號，例如「喇叭 (Realtek(R) Audio)」。 */
export function shortName(name: string): string {
  if (!name.endsWith(')')) return name
  let depth = 0
  for (let at = name.length - 1; at >= 0; at--) {
    if (name[at] === ')') depth++
    else if (name[at] === '(' && --depth === 0) return name.slice(0, at).trimEnd() || name
  }
  return name
}
