import type { Panel } from '../state/panel.svelte.ts'
import type { Moving } from '../state/view.ts'
import { scrollNearEdge, trackPointer } from './edit/drag.ts'

/** 滑鼠停在邊緣不動時，也要繼續捲動。 */
const FRAME_MS = 16

interface Target {
  group: () => string
  /** 指著時展開裡面的輸出。 */
  open?: () => void
}

/**
 * 把推桿拖到別的輸出。能不能換、能換到哪裡都看插件宣告的選項，見 panel.svelte.ts 的 placesFor；
 * 放下和從選單選擇相同，由插件切換。
 */
export class FaderMove implements Moving {
  readonly #panel: Panel
  readonly #onstart: () => void
  id = $state<string | null>(null)
  /** 滑鼠在視窗的哪裡。 */
  at = $state.raw({ x: 0, y: 0 })
  readonly #targets = new Map<Element, Target>()
  /** 滑鼠指著哪一個。 */
  #over = $state.raw<Element | null>(null)
  readonly #places = $derived.by(() => (this.id === null ? null : this.#panel.placesFor(this.id)))

  /** `onstart` 在開始拖曳時執行，例如收起蓋住畫面的選單。 */
  constructor(panel: Panel, onstart: () => void) {
    this.#panel = panel
    this.#onstart = onstart
  }

  canMove = (id: string) => !this.#panel.touring && this.#panel.placesFor(id).size > 0

  source = (element: HTMLElement, fader: () => string) => {
    const listening = new AbortController()
    const { signal } = listening
    element.addEventListener('pointerdown', (event) => this.#grab(fader(), event, signal), { signal })
    // 瀏覽器自己的拖曳 (例如圖片) 會中斷指標
    element.addEventListener('dragstart', (event) => this.canMove(fader()) && event.preventDefault(), { signal })
    const stop = $effect.root(() => {
      $effect(() => {
        element.style.touchAction = this.canMove(fader()) ? 'none' : ''
      })
    })
    return () => {
      stop()
      element.style.touchAction = ''
      listening.abort()
    }
  }

  target = (element: HTMLElement, group: () => string, open?: () => void) => {
    const target = { group, open }
    this.#targets.set(element, target)
    const stop = $effect.root(() => {
      $effect(() => {
        const accepts = this.#accepts(target)
        if (accepts === null) element.removeAttribute('data-accepts')
        else element.setAttribute('data-accepts', accepts)
        element.toggleAttribute('data-over', accepts === 'yes' && this.#over === element)
      })
    })
    return () => {
      stop()
      this.#targets.delete(element)
      for (const name of ['data-accepts', 'data-over']) element.removeAttribute(name)
    }
  }

  #accepts({ group, open }: Target): 'yes' | 'here' | 'no' | null {
    if (this.id === null) return null
    if (open || this.#places!.has(group())) return 'yes'
    return this.#panel.snapshot.faders[this.id]?.group === group() ? 'here' : 'no'
  }

  #grab(id: string, event: PointerEvent, removed: AbortSignal) {
    if (event.button !== 0 || this.id !== null || !this.canMove(id)) return
    const ending = new AbortController()
    let stop = () => {}
    trackPointer(event, {
      signal: AbortSignal.any([removed, ending.signal]),
      onmove: ({ clientX, clientY }) => {
        this.at = { x: clientX, y: clientY }
        if (this.id === null) stop = this.#start(id, () => ending.abort())
        this.#look()
      },
      onend: () => {
        this.#look()
        const group = this.#over && this.#targets.get(this.#over)?.group()
        stop()
        if (group) void this.#panel.moveTo(id, group)
      },
      oncancel: () => stop(),
    })
  }

  /** 回傳結束時的收尾；不留下任何狀態。 */
  #start(id: string, cancel: () => void): () => void {
    this.id = id
    this.#onstart()
    const listening = new AbortController()
    const { signal } = listening
    addEventListener('blur', cancel, { signal })
    document.addEventListener('visibilitychange', cancel, { signal })
    // 滾輪只捲動畫面，不能調整滑鼠下的推桿或切換輸出
    addEventListener('wheel', (event) => event.stopPropagation(), { signal, capture: true, passive: true })
    const timer = setInterval(() => this.#scroll(), FRAME_MS)
    const unwatch = $effect.root(() => {
      // 插件斷線、推桿消失或進入編輯版面
      $effect(() => {
        if (!this.canMove(id)) cancel()
      })
    })
    return () => {
      listening.abort()
      clearInterval(timer)
      unwatch()
      this.id = this.#over = null
    }
  }

  /** 找出滑鼠指著的輸出。 */
  #look() {
    const { x, y } = this.at
    let over = document.elementFromPoint(x, y)
    while (over && !this.#targets.has(over)) over = over.parentElement
    if (over === this.#over) return
    this.#over = over
    if (over) this.#targets.get(over)!.open?.()
  }

  /** 捲動裡面有輸出的區域；內容移動後，滑鼠指著的也不同。 */
  #scroll() {
    const targets = [...this.#targets.keys()]
    for (let area = document.elementFromPoint(this.at.x, this.at.y); area; area = area.parentElement) {
      const view = area
      if (targets.some((target) => target !== view && view.contains(target))) scrollNearEdge(view, this.at)
    }
    this.#look()
  }
}
