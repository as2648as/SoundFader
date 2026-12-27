import { tick } from 'svelte'
import type { Editor } from '../../state/editor.svelte.ts'
import { trackPointer } from './drag.ts'

/** 移動超過這個距離才算拖曳，否則是切換輸出。 */
const DRAG_START = 5

/** 同一段的輸出；清單依插件分段，不能拖到別的插件那一段。 */
const peersOf = (item: HTMLElement) => [...item.parentElement!.querySelectorAll<HTMLElement>(':scope > [data-output]')]
const idsOf = (items: HTMLElement[]) => items.map((item) => item.dataset.output!)

/** 用滑鼠或鍵盤調整輸出的順序。拖曳時畫面立即重排，放開後才送出。 */
export class OutputDrag {
  #editor: () => Editor
  dragging = $state<string | null>(null)

  constructor(editor: () => Editor) {
    this.#editor = editor
  }

  grab = (id: string, event: PointerEvent) => {
    if (event.button !== 0) return
    const item = event.currentTarget as HTMLElement
    const vertical = item.closest('[role=tablist]')!.getAttribute('aria-orientation') === 'vertical'
    const at = ({ clientX, clientY }: MouseEvent) => (vertical ? clientY : clientX)
    const start = at(event)
    const editor = this.#editor()

    trackPointer({
      onmove: (moved) => {
        if (this.dragging === null && Math.abs(at(moved) - start) <= DRAG_START) return
        this.dragging = id
        const { groups } = editor.host.data()
        const peers = peersOf(item)
        const next = idsOf(
          peers.filter((peer) => {
            const box = peer.getBoundingClientRect()
            return at(moved) < (vertical ? box.top + box.height / 2 : box.left + box.width / 2)
          }),
        ).find((other) => other !== id && !groups[other].hidden)
        editor.moveOutput(id, next ?? null, idsOf(peers))
      },
      onend: () => {
        if (this.dragging === null) return
        this.#stop()
        void editor.commitOutputs()
      },
      oncancel: () => {
        if (this.dragging !== null) this.#stop()
        editor.cancelOutputs()
      },
    })
  }

  /** 放開後瀏覽器還會送出一次點擊，不能當成切換輸出。 */
  #stop() {
    this.dragging = null
    const ignored = new AbortController()
    addEventListener('click', (event) => event.stopPropagation(), { capture: true, signal: ignored.signal })
    setTimeout(() => ignored.abort())
  }

  nudge = async (id: string, step: -1 | 1, item: HTMLElement) => {
    void this.#editor().nudgeOutput(id, step, idsOf(peersOf(item)))
    // 換位置時瀏覽器會取消焦點，要還回去才能連續按
    await tick()
    item.focus({ preventScroll: true })
    item.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
}
