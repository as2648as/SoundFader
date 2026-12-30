import { SvelteSet } from 'svelte/reactivity'
import type { ReadyStyle } from '../style-plugins/api.ts'

/** 決定每支推桿用哪一種樣式。不合格的樣式不再使用，重新載入插件後是新的物件，會再試一次。 */
export class Styles {
  #available: () => readonly ReadyStyle[]
  #fallback: ReadyStyle
  #failed = new SvelteSet<ReadyStyle>()

  constructor(available: () => readonly ReadyStyle[], fallback: ReadyStyle) {
    this.#available = available
    this.#fallback = fallback
  }

  /** 依序找第一個可以用的；選的都不能用時一律用備用的，和排法相同。 */
  pick(wanted: readonly string[]): ReadyStyle {
    const usable = this.#available().filter((style) => !this.#failed.has(style))
    for (const id of wanted) {
      const found = usable.find((style) => style.id === id)
      if (found) return found
    }
    return this.#fallback
  }

  /** 之後不再使用這種樣式。第一次回傳 true，要告訴使用者；備用的沒有別的可以換，所以不處理。 */
  fail(style: ReadyStyle, reason: unknown): boolean {
    if (style === this.#fallback || this.#failed.has(style)) return false
    console.warn(`樣式 ${style.id} 不能使用`, reason)
    this.#failed.add(style)
    return true
  }
}
