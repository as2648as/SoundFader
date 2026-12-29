import { tick } from 'svelte'
import type { Editor } from '../../state/editor.svelte.ts'
import { trackPointer } from './drag.ts'

const gripOf = (id: string) =>
  document.querySelector<HTMLElement>(`[data-channel=${CSS.escape(id)}] [data-grip]`)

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
    const byRows = grip.dataset.grip === 'rows'
    const editor = this.#editor()
    const { group } = editor.host.data().faders[id]

    /** 第一支中線在滑鼠之後的推桿；鎖定的不會移動，不能當作位置。 */
    const move = ({ clientX, clientY }: PointerEvent) => {
      this.dragging = id
      const { faders } = editor.host.data()
      const next = [...document.querySelectorAll<HTMLElement>('[data-channel]')].find((channel) => {
        const other = faders[channel.dataset.channel!]
        if (other?.group !== group || other.id === id || other.slot !== null || (other.hidden && !other.master)) return false
        const box = channel.getBoundingClientRect()
        return byRows ? clientY < box.top + box.height / 2 : clientX < box.left + box.width / 2
      })
      editor.moveFader(id, next?.dataset.channel ?? null)
    }
    trackPointer(event, {
      onmove: move,
      onend: () => {
        this.dragging = null
        void editor.commitOrder()
      },
      oncancel: () => {
        this.dragging = null
        editor.cancelOrder()
      },
    })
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
