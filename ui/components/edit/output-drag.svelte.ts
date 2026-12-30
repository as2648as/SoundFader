import { tick } from 'svelte'
import type { Editor } from '../../state/editor.svelte.ts'
import { trackPointer } from './drag.ts'

/** 同一段的輸出是同一個上層元素裡的；清單依插件分段，不能拖到別的插件那一段。 */
const peersOf = (item: HTMLElement) => [...item.parentElement!.querySelectorAll<HTMLElement>(':scope > [data-output]')]
/** 由上往下排；否則是由左往右。 */
const isStacked = ([first, second]: HTMLElement[]) =>
  second !== undefined && second.getBoundingClientRect().top >= first.getBoundingClientRect().bottom - 1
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
    const vertical = isStacked(peersOf(item))
    const at = ({ clientX, clientY }: MouseEvent) => (vertical ? clientY : clientX)
    const editor = this.#editor()

    trackPointer(event, {
      onmove: (moved) => {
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
        this.dragging = null
        void editor.commitOutputs()
      },
      oncancel: () => {
        this.dragging = null
        editor.cancelOutputs()
      },
    })
  }

  nudge = async (id: string, step: -1 | 1, item: HTMLElement) => {
    void this.#editor().nudgeOutput(id, step, idsOf(peersOf(item)))
    // 換位置時瀏覽器會取消焦點，要還回去才能連續按
    const focused = document.activeElement as HTMLElement | null
    await tick()
    focused?.focus({ preventScroll: true })
    item.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
}
