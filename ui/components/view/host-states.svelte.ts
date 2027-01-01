/** 插件從核心接口讀到的資料。主畫面與每個小工具看到的都相同，所以只整理一份；沒有人使用時不整理。 */
import { createContext } from 'svelte'
import { locale } from '../../i18n/index.svelte.ts'
import type { HostState } from '../../layout-plugins/view.ts'
import type { Panel } from '../../state/panel.svelte.ts'
import { reuse, runnableOf, stateOf } from './state.ts'

/** `data` 是每個插件各自存的。 */
type Shared = Omit<HostState, 'data'>

export class HostStates {
  readonly #panel: Panel
  #overloaded = $state.raw<ReadonlySet<string>>(new Set())
  #users = 0
  #stop: (() => void) | undefined
  #last: Shared | undefined

  constructor(panel: Panel) {
    this.#panel = panel
  }

  #selected = $derived.by(() => {
    const { selection } = this.#panel.editor
    return selection?.kind === 'channel' || selection?.kind === 'pad' ? selection.id : null
  })

  // 音量改變時整份都是新的物件，沒有改變的部分換回原本的，插件才不必全部重畫
  readonly current: Shared = $derived.by(() => {
    const panel = this.#panel
    const state = stateOf({
      language: locale.current,
      groups: panel.groups,
      selected: panel.selectedGroup?.id ?? null,
      main: panel.snapshot.main,
      pads: panel.pads,
      runnable: runnableOf(panel.snapshot, panel.say, panel.optionImage),
      editing: { active: panel.editor.active, selected: this.#selected },
      soloButton: panel.settings.soloButton,
      overloaded: this.#overloaded,
    })
    return (this.#last = reuse(this.#last, state))
  })

  /** 使用期間才留意有沒有過載；回傳停止的函式。 */
  use(): () => void {
    if (this.#users++ === 0) {
      this.#stop = this.#panel.meters.watchOverloaded(
        () => this.#panel.groups.flatMap(({ channels }) => channels.map(({ id }) => id)),
        (now) => (this.#overloaded = now),
      )
    }
    return () => {
      if (--this.#users > 0) return
      this.#stop?.()
      this.#overloaded = new Set()
    }
  }
}

export const [useHostStates, provideHostStates] = createContext<HostStates>()
