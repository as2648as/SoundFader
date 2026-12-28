import { SvelteMap } from 'svelte/reactivity'
import type { Connection } from './api.ts'

/**
 * 外部插件的程式和畫面在一起執行，寫錯時畫面會停住，連設定都打不開。
 * 所以第一次執行前先請核心留下記號，順利執行完才清除；下次開啟時記號還在，核心就不再提供它的檔案。
 */
export class Trials {
  #request: Connection['request']
  /** 核心已經留下記號的插件。 */
  #marked = new Set<string>()
  /** `ready` 是可以執行，但還沒執行過。內容重新載入後是不同的物件，要重新試。 */
  #states = new SvelteMap<object, { plugin: string; state: 'marking' | 'ready' | 'done' }>()

  constructor(request: Connection['request']) {
    this.#request = request
  }

  /** 核心寫好記號後才完成。 */
  async mark(plugin: string) {
    this.#marked.add(plugin)
    await this.#send(plugin, true)
  }

  unmark(plugin: string) {
    if (!this.#marked.delete(plugin)) return
    // 記號是同一個插件共用的，準備好但還沒執行的要重新留
    for (const [item, one] of this.#states) if (one.plugin === plugin && one.state === 'ready') this.#states.delete(item)
    void this.#send(plugin, false)
  }

  /** 畫面還有反應，所以都不是停住了；結束或重新載入前呼叫。 */
  unmarkAll() {
    for (const plugin of [...this.#marked]) this.unmark(plugin)
  }

  isReady(item: object): boolean {
    const state = this.#states.get(item)?.state
    return state === 'ready' || state === 'done'
  }

  async prepare(plugin: string, item: object) {
    if (this.#states.has(item)) return
    this.#states.set(item, { plugin, state: 'marking' })
    await this.mark(plugin)
    this.#states.set(item, { plugin, state: 'ready' })
  }

  /** 執行過一次，不論結果正不正確。 */
  ran(plugin: string, item: object) {
    if (this.#states.get(item)?.state !== 'ready') return
    this.#states.set(item, { plugin, state: 'done' })
    // 同時用到同一個插件的好幾種樣式時，全部執行過才清除
    const others = [...this.#states.values()].filter((one) => one.plugin === plugin)
    if (others.every(({ state }) => state === 'done')) this.unmark(plugin)
  }

  async #send(plugin: string, running: boolean) {
    try {
      await this.#request('page.trial', { plugin, running })
    } catch (error) {
      console.warn(`無法記住插件 ${plugin} 是否正在執行`, error)
    }
  }
}
