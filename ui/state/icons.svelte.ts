import { SvelteMap } from 'svelte/reactivity'
import type { ApiIcon, Connection } from './api.ts'
import type { Icon } from './view.ts'

const DEFAULT: Icon = { kind: 'builtin', name: 'volume-high' }

/** 插件的圖示依代號保存；還沒取得或取不到時用內建圖示。 */
export class Icons {
  #connection: Connection
  #images = new SvelteMap<string, string>()
  #requested = new Set<string>()

  constructor(connection: Connection) {
    this.#connection = connection
  }

  async load(plugin: string, icon: string) {
    const id = `${plugin}\n${icon}`
    if (this.#requested.has(id)) return
    this.#requested.add(id)
    try {
      const { type, data } = await this.#connection.request('plugin.icon', { plugin, icon })
      this.#images.set(id, `data:${type};base64,${data}`)
    } catch (error) {
      console.warn(`無法取得插件 ${plugin} 的圖示 ${icon}`, error)
    }
  }

  view(icon: ApiIcon | null): Icon {
    if (icon === null) return DEFAULT
    if ('builtin' in icon) return { kind: 'builtin', name: icon.builtin }
    const url = this.image(icon)
    return url === null ? DEFAULT : { kind: 'image', url }
  }

  /** 插件圖示的網址；沒有，或還沒取得時是 null。 */
  image(icon: ApiIcon | null): string | null {
    return icon !== null && 'plugin' in icon ? (this.#images.get(`${icon.plugin}\n${icon.id}`) ?? null) : null
  }

  isDefault(icon: ApiIcon | null): boolean {
    return icon === null || ('plugin' in icon && this.image(icon) === null)
  }
}
