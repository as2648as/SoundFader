import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import { hasDevice, type Fader, type Group, type Plugin } from './api.ts'
import type { Panel } from './panel.svelte.ts'

/** 插件現在能不能用；`waiting` 是馬上就會知道結果。 */
export type Readiness = 'ready' | 'waiting' | 'unavailable' | 'disabled'

/** 同一個來源在所有輸出共用一個名稱；接不同聲道的分開取名，才分得出來。 */
export interface SourceRow {
  key: string
  /** 軟體裡的名稱。 */
  original: string
  fader: Fader
}

/** 第一次開啟時的選擇。完成後才一次送出，中途關閉就從頭開始。 */
export class Setup {
  page = $state<'plugins' | 'faders'>('plugins')
  busy = $state(false)
  failed = $state(false)
  readonly #panel: Panel
  /** 使用者改過的選擇；還沒改過時是 null，依偵測的結果預選。 */
  #chosen = $state.raw<ReadonlySet<string> | null>(null)
  /** 輸入過的名稱，以輸出或來源為鍵。裝置離線時仍然留著。 */
  #names = new SvelteMap<string, string>()
  /** 不要的推桿；之後才找到的預設要放上面板。 */
  #skipped = new SvelteSet<string>()

  constructor(panel: Panel) {
    this.#panel = panel
  }

  // ---- 選插件 ----

  /** 能控制軟體的插件，以及自行加入的插件。 */
  plugins: Plugin[] = $derived.by(() => this.#panel.plugins.filter((plugin) => !plugin.builtin || hasDevice(plugin)))

  readiness({ enabled, state, listed }: Plugin): Readiness {
    if (!enabled) return 'disabled'
    if (state === 'connected') return listed ? 'ready' : 'waiting'
    return state === 'starting' || state === 'restarting' ? 'waiting' : 'unavailable'
  }

  /** 有來源的插件要由使用者選「來源 → 輸出」；沒有的會自動列出推桿。 */
  needsPicking = ({ id }: Plugin) => this.#panel.snapshot.sources.some((source) => source.plugin === id)

  /** 沒有改過時，優先預選需要挑選的內建插件；沒有偵測到時選會自動列出的。 */
  #suggested = $derived.by(() => {
    const ready = this.plugins.filter((plugin) => plugin.builtin && this.readiness(plugin) === 'ready')
    return ready.find(this.needsPicking) ?? ready[0]
  })

  /** 選好的插件。 */
  chosen: Plugin[] = $derived.by(() =>
    this.plugins.filter((plugin) => {
      if (!plugin.enabled || !hasDevice(plugin)) return false
      return this.#chosen ? this.#chosen.has(plugin.id) : plugin === this.#suggested
    }),
  )

  choose(id: string, on: boolean) {
    const chosen = new Set(this.#chosen ?? this.chosen.map((plugin) => plugin.id))
    if (on) chosen.add(id)
    else chosen.delete(id)
    this.#chosen = chosen
  }

  /** 按過「下一步」就算選好；之後離線也不再改選別的。 */
  confirm() {
    this.#chosen = new Set(this.chosen.map((plugin) => plugin.id))
  }

  /** 選好的都有結果，而且至少有一個能用。 */
  canContinue = $derived.by(() => {
    const states = this.chosen.map((plugin) => this.readiness(plugin))
    return states.includes('ready') && !states.includes('waiting')
  })

  hasFaderPage = $derived.by(() =>
    this.chosen.some((plugin) => this.readiness(plugin) === 'ready' && this.needsPicking(plugin)),
  )

  // ---- 選推桿與名稱 ----

  /** 要挑選的插件；中途離線時仍留在畫面上。 */
  picking: Plugin[] = $derived.by(() => this.chosen.filter(this.needsPicking))
  automatic: Plugin[] = $derived.by(() => this.chosen.filter((plugin) => !this.needsPicking(plugin)))
  searching = $derived.by(() => this.picking.some((plugin) => plugin.searching || this.readiness(plugin) === 'waiting'))

  outputs: { group: Group; faders: Fader[] }[] = $derived.by(() => {
    const { groups, groupOrder, faders } = this.#panel.snapshot
    return groupOrder
      .map((id) => groups[id])
      .filter((group) => this.picking.some(({ id }) => id === group.plugin))
      .map((group) => ({ group, faders: group.faders.map((id) => faders[id]).filter((fader) => fader?.removable) }))
      .filter(({ group, faders }) => faders.length > 0 || (group.online && group.availability !== 'absent'))
  })

  sources: SourceRow[] = $derived.by(() => {
    const rows = new Map<string, SourceRow>()
    for (const fader of this.outputs.flatMap((output) => output.faders)) {
      const key = this.#sourceKey(fader)
      if (!rows.has(key)) rows.set(key, { key, original: this.#original(fader), fader })
    }
    return [...rows.values()]
  })

  #sourceKey = ({ routes }: Fader) =>
    JSON.stringify(routes.map(({ source, channels }) => [source, [...new Set(channels.map(({ from }) => from))].sort()]))

  #original = (fader: Fader) => fader.defaultNames.map(this.#panel.say).join(' + ')

  /** 輸入框的內容。 */
  nameOf = (key: string, original: string) => this.#names.get(key) ?? original

  rename(key: string, name: string) {
    this.#names.set(key, name)
  }

  /** 清空就是恢復原本的名稱。 */
  settle(key: string) {
    if (!this.#names.get(key)?.trim()) this.#names.delete(key)
  }

  titleOf = (fader: Fader) => this.#renamed(this.#sourceKey(fader), this.#original(fader)) ?? this.#original(fader)

  /** 和原本不同的名稱；相同時不存，之後才會跟著軟體改變。 */
  #renamed(key: string, original: string): string | null {
    const name = this.#names.get(key)?.trim()
    return name && name !== original ? name : null
  }

  isPicked = (id: string) => !this.#skipped.has(id)

  pick(id: string, on: boolean) {
    if (on) this.#skipped.delete(id)
    else this.#skipped.add(id)
  }

  picked: Fader[] = $derived.by(() => this.outputs.flatMap(({ faders }) => faders.filter(({ id }) => this.isPicked(id))))

  // ---- 完成 ----

  /** `create` 是 false 時先不建立需要挑選的推桿。 */
  async finish(create: boolean) {
    const picked = create ? this.picked : []
    const names = [
      ...this.outputs.map(({ group }) => [group.id, this.#renamed(group.id, this.#panel.say(group.defaultName))] as const),
      ...picked.map((fader) => [fader.id, this.#renamed(this.#sourceKey(fader), this.#original(fader))] as const),
    ]
    const picking = this.page === 'faders' ? this.picking : []
    this.busy = true
    this.failed = false
    try {
      await this.#panel.request('setup.finish', {
        plugins: this.chosen.map(({ id }) => id),
        faders: Object.fromEntries(
          picking.map(({ id }) => [id, picked.filter(({ plugin }) => plugin === id).map((fader) => fader.id)]),
        ),
        names: Object.fromEntries(names.filter(([, name]) => name !== null)) as Record<string, string>,
      })
    } catch (error) {
      console.warn('沒有完成第一次開啟', error)
      this.failed = true
    }
    this.busy = false
  }
}
