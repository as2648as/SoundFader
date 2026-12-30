import type { Layout } from '../layout-plugins/api.ts'
import { readLayouts } from '../layout-plugins/read.ts'
import type { ReadyStyle } from '../style-plugins/api.ts'
import { readStyles } from '../style-plugins/read.ts'
import type { Widget } from '../widget-plugins/api.ts'
import { readWidgets } from '../widget-plugins/read.ts'
import { MODULES, type Connection, type ModuleAbility, type Plugin } from './api.ts'

/** 取得插件的模組；`load` 是核心給的編號，內容改變時一定不同。 */
export type ImportModule = (plugin: string, ability: ModuleAbility, load: number) => Promise<unknown>

/** 每一種能力提供的內容。 */
interface Contents {
  layouts: Layout
  styles: ReadyStyle
  widgets: Widget
}

/** 每一種能力只有讀取的方式不同，載入的流程都一樣。內容不正確時拋出原因。 */
const READERS: { [A in ModuleAbility]: (plugin: string, module: unknown) => Contents[A][] } = {
  layouts: readLayouts,
  styles: readStyles,
  widgets: readWidgets,
}

/** 等這麼久還沒載入時，先用別的代替；之後載入了仍然可以用。 */
const LIMIT_MS = 3000

interface Entry {
  plugin: string
  ability: ModuleAbility
  load: number
  state: 'waiting' | 'late' | 'ready' | 'failed'
  items: Contents[ModuleAbility][]
}

const keyOf = (plugin: string, ability: ModuleAbility) => `${plugin} ${ability}`

/** 載入啟用中的插件在畫面裡執行的檔案，並把結果回報給核心。 */
export class Modules {
  #import: ImportModule
  #request: Connection['request']
  #entries = $state.raw<Record<string, Entry>>({})
  #running = false
  /** 正在使用的插件，最先載入。 */
  #first: readonly string[] = []

  constructor(load: ImportModule, request: Connection['request']) {
    this.#import = load
    this.#request = request
  }

  /** 核心的插件改變時呼叫；沒有改變的不會重新載入。 */
  sync(plugins: readonly Plugin[], first: readonly string[]) {
    this.#first = first
    const entries: Record<string, Entry> = {}
    for (const plugin of plugins) {
      for (const ability of MODULES) {
        const load = plugin.enabled ? (plugin[ability]?.load ?? null) : null
        if (load === null) continue
        const key = keyOf(plugin.id, ability)
        const current = this.#entries[key]
        entries[key] =
          current?.load === load
            ? current
            : { plugin: plugin.id, ability, load, state: 'waiting', items: [] }
      }
    }
    const keys = Object.keys(entries)
    if (keys.length === Object.keys(this.#entries).length && keys.every((key) => entries[key] === this.#entries[key])) return
    this.#entries = entries
    void this.#run()
  }

  items<A extends ModuleAbility>(plugin: string, ability: A): readonly Contents[A][] {
    return (this.#entries[keyOf(plugin, ability)]?.items ?? []) as Contents[A][]
  }

  /** 還在載入，而且沒有等太久。 */
  isWaiting(plugin: string, ability: ModuleAbility): boolean {
    return this.#entries[keyOf(plugin, ability)]?.state === 'waiting'
  }

  /** 一次載入一個，正在使用的最先。 */
  async #run() {
    if (this.#running) return
    this.#running = true
    for (;;) {
      const waiting = Object.values(this.#entries).filter(({ state }) => state === 'waiting')
      const next = waiting.find(({ plugin }) => this.#first.includes(plugin)) ?? waiting[0]
      if (!next) break
      await this.#load(next)
    }
    this.#running = false
  }

  async #load(entry: Entry) {
    let timer: ReturnType<typeof setTimeout> | undefined
    const late = new Promise((resolve) => (timer = setTimeout(resolve, LIMIT_MS)))
    await Promise.race([this.#read(entry), late])
    clearTimeout(timer)
    this.#change(entry, (current) => (current.state === 'waiting' ? { ...current, state: 'late' } : current))
  }

  async #read(entry: Entry) {
    const { plugin, ability, load } = entry
    let items: Contents[ModuleAbility][] | null = null
    try {
      items = READERS[ability](plugin, await this.#import(plugin, ability, load))
    } catch (error) {
      console.warn(`無法使用插件 ${plugin} 的 ${ability}`, error)
    }
    if (!this.#change(entry, (current) => ({ ...current, state: items ? 'ready' : 'failed', items: items ?? [] }))) return
    const listed = items && items.map(({ id, name, options }) => ({ id, name, options }))
    // 核心忙碌時很晚才回覆，不能讓後面的插件一起等
    this.#request('page.module', { plugin, ability, load, items: listed }).catch((error) =>
      console.warn(`無法回報插件 ${plugin} 的 ${ability}`, error),
    )
  }

  /** 載入期間可能已經停用或換成新的，這時不改變也回傳 false。 */
  #change({ plugin, ability, load }: Entry, change: (current: Entry) => Entry): boolean {
    const key = keyOf(plugin, ability)
    const current = this.#entries[key]
    if (current?.load !== load) return false
    this.#entries = { ...this.#entries, [key]: change(current) }
    return true
  }
}
