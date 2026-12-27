import { tick } from 'svelte'
import type { Editor } from '../../state/editor.svelte.ts'

const gripOf = (id: string) =>
  document.querySelector<HTMLElement>(`[data-channel=${CSS.escape(id)}] [data-grip]`)

/** 方向鍵對應的移動方向；直向與橫向的推桿都適用。 */
export const arrowStep = ({ key }: KeyboardEvent): -1 | 1 | undefined =>
  ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as const)[key]

/** 用滑鼠或鍵盤調整推桿的順序。拖曳時畫面立即重排，放開後才送出。 */
export class FaderDrag {
  #editor: () => Editor
  dragging = $state<string | null>(null)

  constructor(editor: () => Editor) {
    this.#editor = editor
  }

  grab = (id: string, event: PointerEvent) => {
    if (event.button !== 0) return
    event.preventDefault()
    const grip = event.currentTarget as HTMLElement
    grip.focus({ preventScroll: true })
    const list = grip.closest('[data-channel]')!.parentElement!
    const byRows = list.hasAttribute('data-rows')
    const editor = this.#editor()
    this.dragging = id

    /** 第一支中線在滑鼠之後的推桿；鎖定的不會移動，不能當作位置。 */
    const move = ({ clientX, clientY }: PointerEvent) => {
      const { faders } = editor.host.data()
      const next = [...list.querySelectorAll<HTMLElement>(':scope > [data-channel]')].find((channel) => {
        const other = faders[channel.dataset.channel!]
        if (!other || other.id === id || other.slot !== null || (other.hidden && !other.master)) return false
        const box = channel.getBoundingClientRect()
        return byRows ? clientY < box.top + box.height / 2 : clientX < box.left + box.width / 2
      })
      editor.moveFader(id, next?.dataset.channel ?? null)
    }
    const stop = () => {
      listening.abort()
      this.dragging = null
    }
    const cancel = () => {
      stop()
      editor.cancelOrder()
    }
    const listening = new AbortController()
    const options = { signal: listening.signal }
    addEventListener('pointermove', move, options)
    addEventListener(
      'pointerup',
      () => {
        stop()
        void editor.commitOrder()
      },
      options,
    )
    addEventListener('pointercancel', cancel, options)
    // 在其他地方收到之前攔下來，否則會連編輯版面一起離開
    addEventListener(
      'keydown',
      (key) => {
        if (key.key !== 'Escape') return
        key.preventDefault()
        cancel()
      },
      { ...options, capture: true },
    )
  }

  nudge = async (id: string, step: -1 | 1) => {
    const focused = document.activeElement
    void this.#editor().nudgeFader(id, step)
    // 推桿換位置時瀏覽器會取消焦點，要還回去才能連續按
    await tick()
    if (focused instanceof HTMLElement && focused.isConnected) focused.focus({ preventScroll: true })
    gripOf(id)?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
}
