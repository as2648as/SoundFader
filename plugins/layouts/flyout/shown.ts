/** 小面板列出哪些輸出與推桿，以及收合的紀錄。 */
import type { Json } from '../../../ui/layout-plugins/api.ts'
import type { FaderState, GroupState, HostState, OptionItemState, OptionState } from '../../../ui/layout-plugins/view.ts'

export interface Output {
  group: GroupState
  /** 正在播放的程式，不含總輸出。 */
  playing: FaderState[]
}

type Shown = Pick<HostState, 'groups' | 'faders' | 'main' | 'options'>

const playingIn = ({ faders }: Shown, group: GroupState) =>
  group.faders.map((id) => faders[id]).filter(({ master, idle, missing }) => !master && !idle && !missing)

/** 主要輸出一定列出，而且在最上面；其他的有程式在播放時才列出。 */
export function outputsOf(host: Shown): Output[] {
  const outputs = host.groups.map((group) => ({ group, playing: playingIn(host, group) }))
  const isMain = ({ group }: Output) => group.id === host.main?.group
  return [...outputs.filter(isMain), ...outputs.filter((output) => !isMain(output) && output.playing.length > 0)]
}

/** 換主要輸出的選項，以及可以換到的輸出；沒有別的可以選時是 null。 */
export function mainChoices({ main, options }: Shown): { option: OptionState; items: OptionItemState[] } | null {
  const option = options.find(({ id }) => id === main?.option)
  const items = option?.items.filter(({ group }) => group !== null) ?? []
  return option && items.length > 1 ? { option, items } : null
}

/** 收合的輸出；裝置拔除後仍留著，插回來時才會相同。看不懂的內容當成都沒有收合。 */
export function foldedOf(data: Json): string[] {
  const folded = typeof data === 'object' && data !== null && !Array.isArray(data) ? data.folded : undefined
  return Array.isArray(folded) ? folded.filter((id) => typeof id === 'string') : []
}

export const toggled = (folded: readonly string[], id: string): string[] =>
  folded.includes(id) ? folded.filter((other) => other !== id) : [...folded, id]
