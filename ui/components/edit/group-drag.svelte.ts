import { tick } from 'svelte'
import type { Action, Box } from '../../layout-plugins/api.ts'
import { runChange } from '../../layout/arranging.ts'
import type { Arrangement, Editor } from '../../state/editor.svelte.ts'
import type { Placed } from '../overview-layout.svelte.ts'
import { arrowStep, scrollNearEdge, trackPointer } from './drag.ts'

type Kind = 'move' | 'resize'

/** 正在拖曳的群組。 */
interface Dragged {
  id: string
  kind: Kind
}

interface Host {
  editor: () => Editor
  /** 目前畫面上的排列。 */
  placed: () => Placed | null
  /** 放開後讓群組移到定位。 */
  settle: () => void
}

/** 改用備援時，選的排法宣告的動作就不能用；隱藏的群組也不交給排法。 */
function handles({ plugin, input }: Placed, action: Action): boolean {
  if ('id' in action && !input.groups.some(({ id }) => id === action.id)) return false
  if (action.kind === 'toggle') return plugin.edit?.toggle === true
  return action.kind !== 'action' || plugin.actions?.some(({ key }) => key === action.key) === true
}

/** 把一個群組換到第幾個；超出範圍時是 undefined。 */
function reorder(ids: readonly string[], id: string, index: number): string[] | undefined {
  if (index < 0 || index >= ids.length || ids[index] === id) return undefined
  return ids.filter((other) => other !== id).toSpliced(index, 0, id)
}

/**
 * 總覽編輯群組的位置與大小。畫面立即重排，放開後才送出一次。
 * 要放在哪裡由排法決定；只換順序的排法由這裡決定順序。
 */
export class GroupDrag {
  active = $state.raw<Dragged | null>(null)
  /** 放開後會放在哪裡；只換順序時其他群組會讓位，不用另外標示。 */
  drop = $state.raw<Box | null>(null)
  #host: Host
  #cards: HTMLElement | null = null
  /** 滑鼠帶著群組的左上角到哪裡。 */
  #position: { x: number; y: number } | null = null
  /** 按住時群組多寬，以及按在寬度的幾分之幾。 */
  #held = { width: 0, part: 0 }

  constructor(host: Host) {
    this.#host = host
  }

  grab = (id: string, kind: Kind, event: PointerEvent) => {
    const start = this.#host.placed()
    if (event.button !== 0 || !start) return
    const card = (event.currentTarget as HTMLElement).closest<HTMLElement>('[data-card]')!
    const dragged: Dragged = { id, kind }
    const cards = card.parentElement!
    const view = cards.parentElement!
    const at = ({ clientX, clientY }: MouseEvent) => {
      const { left, top } = cards.getBoundingClientRect()
      return { x: clientX - left, y: clientY - top }
    }
    const from = at(event)
    const box = start.result.boxes[id]
    const editor = this.#host.editor()
    const base = editor.arrangement
    const isFree = start.plugin.edit?.move === 'free'
    this.#held = { width: box.width, part: (from.x - box.x) / box.width }
    let over: string | undefined

    trackPointer(event, {
      onmove: (moved) => {
        this.active = dragged
        this.#cards = cards
        scrollNearEdge(view, { x: moved.clientX, y: moved.clientY })
        const now = at(moved)
        const [dx, dy] = [now.x - from.x, now.y - from.y]
        if (kind === 'resize') {
          this.#act(start, base, { kind, id, width: box.width + dx, height: box.height + dy })
          return
        }
        this.#position = { x: box.x + dx, y: box.y + dy }
        if (isFree) this.#act(start, base, { kind, id, ...this.#position })
        else {
          const { input, result } = this.#host.placed()!
          const ids = input.groups.map((group) => group.id)
          const next = ids.find((other) => other !== id && contains(result.boxes[other], now))
          // 停在同一個群組上時不再換，否則換完位置後會來回跳動
          const order = next !== undefined && next !== over ? reorder(ids, id, ids.indexOf(next)) : undefined
          over = next
          if (order) editor.arrange(start.plugin.id, { order }, base)
        }
        this.follow()
      },
      onend: () => {
        this.#stop()
        void editor.commitArrangement()
      },
      oncancel: () => {
        this.#stop()
        editor.cancelArrangement()
      },
    })
  }

  /** 重新排列後，讓拖曳中的群組留在滑鼠下。 */
  follow() {
    const { active } = this
    const placed = this.#host.placed()
    if (!active || !this.#cards || !this.#position || !placed) return
    const box: Box | undefined = placed.result.boxes[active.id]
    if (!box) return
    if (placed.plugin.edit?.move === 'free') this.drop = box
    const card = this.#cardOf(active.id)
    // 換順序後寬度可能跟著同一列的其他群組改變，仍要按在同樣的比例上，才不會離開滑鼠
    const { width, part } = this.#held
    const x = this.#position.x + part * (width - box.width)
    if (card) card.style.translate = `${x - box.x}px ${this.#position.y - box.y}px`
  }

  #cardOf = (id: string) => this.#cards?.querySelector<HTMLElement>(`:scope > [data-card="${CSS.escape(id)}"]`)

  #stop() {
    const { id } = this.active!
    this.#host.settle()
    this.#cardOf(id)?.style.removeProperty('translate')
    this.active = this.drop = this.#position = this.#cards = null
  }

  /** 執行排法的動作，只改畫面。沒有算出正確的結果時回傳 false。 */
  #act({ plugin, input }: Placed, base: Arrangement | null, action: Action): boolean {
    const editor = this.#host.editor()
    try {
      const change = runChange(plugin, input, action)
      // 位置每個畫面共用，只有主畫面能改；其他畫面只收合自己的
      const isMain = editor.host.onScreen.screen === undefined
      if (!isMain && !change.folded) return false
      editor.arrange(plugin.id, isMain ? change : { folded: change.folded }, base)
      return true
    } catch (error) {
      console.warn(`排法 ${plugin.id} 沒有算出正確的結果`, error)
      return false
    }
  }

  /** 不用拖曳的動作：馬上存檔。排法不處理這個動作，或沒有算出正確的結果時回傳 false。 */
  run = (action: Action): boolean => {
    const placed = this.#host.placed()
    const editor = this.#host.editor()
    if (!placed || !handles(placed, action) || !this.#act(placed, editor.arrangement, action)) return false
    void editor.commitArrangement()
    return true
  }

  /** 方向鍵移動一格；按住 Shift 是調整大小。 */
  onkeydown = async (id: string, event: KeyboardEvent) => {
    const placed = this.#host.placed()
    const by = arrowStep(event)
    if (!placed || !by) return
    event.preventDefault()
    const { move, resize } = placed.plugin.edit ?? {}
    const isAcross = event.key === 'ArrowLeft' || event.key === 'ArrowRight'
    if (event.shiftKey ? resize : move === 'free') {
      this.run({ kind: 'step', id, dx: isAcross ? by : 0, dy: isAcross ? 0 : by, resize: event.shiftKey })
    } else if (move === 'order' && !event.shiftKey) {
      const ids = placed.input.groups.map((group) => group.id)
      const order = reorder(ids, id, ids.indexOf(id) + by)
      const editor = this.#host.editor()
      if (order) {
        editor.arrange(placed.plugin.id, { order }, editor.arrangement)
        void editor.commitArrangement()
      }
    }
    const grip = event.currentTarget as HTMLElement
    // 換位置時瀏覽器會取消焦點，要還回去才能連續按
    await tick()
    grip.focus({ preventScroll: true })
    requestAnimationFrame(() => grip.closest('[data-card]')?.scrollIntoView({ block: 'nearest' }))
  }
}

const contains = (box: Box, { x, y }: { x: number; y: number }) =>
  x >= box.x && x < box.x + box.width && y >= box.y && y < box.y + box.height
