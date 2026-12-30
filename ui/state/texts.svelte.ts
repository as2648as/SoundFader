import { SvelteMap } from 'svelte/reactivity'
import { fill, isMessageKey, locale, t } from '../i18n/index.svelte.ts'
import { textOf } from '../layout/arranging.ts'
import { keysLabel } from '../shortcuts/keyboard.svelte.ts'
import type { Connection, Say } from './api.ts'

/** 把代號換成目前語言的句子。插件的語言檔用到時才取得，換語言後舊的仍保留，切回來不必重新詢問。 */
export class Texts {
  #connection: Connection
  #plugins = new SvelteMap<string, Record<string, string>>()
  #requested = new Set<string>()

  constructor(connection: Connection) {
    this.#connection = connection
  }

  /** 事先取得插件的語言檔，避免第一次顯示時閃過代號。 */
  async load(plugin: string, language = locale.current) {
    const id = `${plugin}\n${language}`
    if (this.#requested.has(id)) return
    this.#requested.add(id)
    try {
      const { texts } = await this.#connection.request('plugin.texts', { plugin, language })
      this.#plugins.set(id, texts)
    } catch (error) {
      // 插件可能還沒啟動，下次用到時再試
      this.#requested.delete(id)
      console.warn(`無法取得插件 ${plugin} 的文字`, error)
    }
  }

  say = (say: Say): string => {
    if (typeof say === 'string') return say
    if (!('key' in say)) return textOf(say, locale.current)
    const args: Record<string, string | number> = {}
    for (const [name, value] of Object.entries(say.args ?? {})) {
      args[name] = typeof value === 'number' ? value : this.say(value)
    }
    if (say.key === 'keys') return keysLabel(String(args.keys))
    if (say.plugin === undefined) return isMessageKey(say.key) ? t(say.key, args) : say.key
    return fill(this.#plugins.get(`${say.plugin}\n${locale.current}`)?.[say.key] ?? say.key, args)
  }
}
