/** 一個畫面的浮動視窗，同時只開一個，關閉後把焦點還給開啟它的元素。主視窗與系統匣的小面板各有一份。 */
import { tick, untrack } from 'svelte'
import type { Panel } from '../state/panel.svelte.ts'
import type { PadPressed } from '../state/api.ts'
import type { Popups } from './view/events.svelte.ts'

type Popup =
  /** `option` 是只開啟這個選項的清單。 */
  | { kind: 'channel'; id: string; option?: string; x: number; y: number }
  | {
      kind: 'pad'
      id: string
      anchor: { left: number; top: number; width: number; height: number }
      panel: { width: number; height: number }
    }
  /** 插件畫的內容；`owner` 是開啟它的，`button` 是要開在哪個按鈕旁邊。 */
  | { kind: 'panel'; owner: HTMLElement; button: HTMLElement; label: string; draw: (element: HTMLElement) => () => void }
  // 以下由主視窗自己畫
  | { kind: 'layout' }
  | { kind: 'messages' }
  /** 放不下、收起來的小工具。 */
  | { kind: 'widgets' }
  | { kind: 'widgetMenu'; x: number }

interface Setup {
  panel: Panel
  /** 浮動視窗的位置以它為準。 */
  root: () => HTMLElement
  /** 進入編輯版面；有寫 `id` 時選取那支推桿或輸出。 */
  edit: (id?: string) => void
}

export class PopupState implements Popups {
  readonly #panel: Panel
  readonly #root: () => HTMLElement
  readonly edit: (id?: string) => void
  current = $state.raw<Popup | null>(null)
  /** 關閉後把焦點還給開啟它的元素。 */
  #opener: HTMLElement | null = null

  constructor({ panel, root, edit }: Setup) {
    this.#panel = panel
    this.#root = root
    this.edit = edit
  }

  open(next: Popup) {
    // 教學只能操作圈住的目標
    if (this.#panel.touring) return
    const focused = document.activeElement as HTMLElement | null
    // 從浮動視窗裡開啟另一個時，原本的項目會消失，焦點要還給最初的元素
    if (!focused?.closest('[data-popup]')) this.#opener = focused
    this.close()
    this.current = next
    if (next.kind === 'messages') this.#panel.openMessages()
  }

  close(restoreFocus = false) {
    const { current } = this
    if (!current) return
    if (current.kind === 'messages') this.#panel.closeMessages()
    if (current.kind === 'pad') this.#panel.closePad(current.id)
    this.current = null
    if (restoreFocus) this.#opener?.focus({ preventScroll: true })
  }

  /** 開著同一種時關閉。 */
  toggle(next: Extract<Popup, { kind: 'layout' | 'messages' | 'widgets' }>) {
    if (this.current?.kind === next.kind) this.close()
    else this.open(next)
  }

  /** 點到浮動視窗以外的地方就關閉；能開啟浮動視窗的按鈕由它自己切換。 */
  closeOutside(event: PointerEvent) {
    if (!(event.target as Element).closest('[data-popup], [aria-haspopup], [data-opens]')) this.close()
  }

  openChannelMenu = (id: string, clientX: number, clientY: number, option?: string) => {
    const { current } = this
    if (current?.kind === 'channel' && current.id === id && current.option === option) return this.close()
    const box = this.#root().getBoundingClientRect()
    this.open({ kind: 'channel', id, option, x: clientX - box.left, y: clientY - box.top })
  }

  // ---- 自訂按鈕 ----

  get menuPad(): string | null {
    return this.current?.kind === 'pad' ? this.current.id : null
  }

  padElement = (id: string) => this.#root().querySelector<HTMLElement>(`[data-pad=${CSS.escape(id)}]`)

  /** 用快捷鍵按下時 `pad` 是 null，要開啟選單才把按鈕露出來。 */
  pressPad = async (id: string, pad: HTMLElement | null): Promise<PadPressed['status']> => {
    const panel = this.#panel
    const status = await panel.pressPad(id)
    if (status !== 'menu') return status
    if (!pad) {
      panel.reveal({ type: 'pad', id })
      await tick()
      pad = this.padElement(id)
      pad?.scrollIntoView({ block: 'nearest' })
    }
    // 等結果的時候按鈕可能已經移除，或已經進入編輯版面
    if (!pad?.isConnected || panel.editor.active) {
      panel.closePad(id)
      return status
    }
    const root = this.#root()
    const [box, { left, top, width, height }] = [root.getBoundingClientRect(), pad.getBoundingClientRect()]
    this.open({
      kind: 'pad',
      id,
      anchor: { left: left - box.left, top: top - box.top, width, height },
      panel: { width: root.clientWidth, height: root.clientHeight },
    })
    return status
  }

  /** 看不到選單時，核心也不再等人選；自己畫的排法開啟的也算。 */
  closePadMenus() {
    if (this.current?.kind === 'pad') this.close()
    this.#panel.closePads()
  }

  // ---- 插件畫的內容 ----

  get panelOwner(): HTMLElement | null {
    return this.current?.kind === 'panel' ? this.current.owner : null
  }

  togglePanel = (owner: HTMLElement, label: string, draw: (element: HTMLElement) => () => void) => {
    if (this.panelOwner === owner) return this.close()
    // 從「⋯」裡開啟時，清單會關閉，改開在「⋯」旁邊
    const button = owner.closest('[data-popup]') && this.#opener ? this.#opener : owner
    this.open({ kind: 'panel', owner, button, label, draw })
  }

  closePanel = (owner: HTMLElement) => untrack(() => this.panelOwner === owner && this.close())
}
