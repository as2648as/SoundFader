import type { Panel } from '../../state/panel.svelte.ts'
import type { ChannelEvents, OutputEvents } from '../../state/view.ts'
import { FaderDrag } from '../edit/fader-drag.svelte.ts'
import { OutputDrag } from '../edit/output-drag.svelte.ts'
import type { FaderMove } from '../fader-move.svelte.ts'

/** 主畫面以外、由面板管理的浮動視窗。 */
export interface Popups {
  /** 選單開著的自訂按鈕。 */
  readonly menuPad: string | null
  /** 選擇列是否展開全部輸出。 */
  readonly outputsOpen: boolean
  openOutputs: (open: boolean) => void
  /** 有寫 `option` 時只開啟這個選項的清單。 */
  openChannelMenu: (id: string, x: number, y: number, option?: string) => void
  /** 按下自訂按鈕；要從選單選時，在按鈕旁邊開啟。 */
  pressPad: (id: string, pad: HTMLElement) => void
  /** 旁邊開著內容的按鈕。 */
  readonly panelOwner: HTMLElement | null
  /** 在按鈕旁邊開啟由插件畫的內容，已經開著時關閉。`draw` 回傳關閉時的收尾。 */
  togglePanel: (owner: HTMLElement, label: string, draw: (element: HTMLElement) => () => void) => void
  /** 按鈕消失時，它的內容也要關閉。 */
  closePanel: (owner: HTMLElement) => void
}

/** 推桿與輸出回報的操作要做什麼；內建畫面與自己畫的排法共用。 */
export class ViewEvents {
  readonly #panel: Panel
  readonly #popups: Popups
  readonly move: FaderMove
  readonly #faders: FaderDrag
  readonly #outputs: OutputDrag

  constructor(panel: Panel, popups: Popups, move: FaderMove) {
    this.#panel = panel
    this.#popups = popups
    this.move = move
    this.#faders = new FaderDrag(() => panel.editor)
    this.#outputs = new OutputDrag(() => panel.editor)
  }

  channels: ChannelEvents = $derived.by(() => {
    const { hold, setLevel, setMute, setSolo, styleEvents, editor } = this.#panel
    const { dragging, grab, nudge } = this.#faders
    return {
      hold,
      level: setLevel,
      mute: setMute,
      solo: setSolo,
      menu: this.#popups.openChannelMenu,
      styles: styleEvents,
      move: this.move,
      edit: editor.active
        ? {
            selected: editor.selection?.kind === 'channel' ? editor.selection.id : null,
            dragging,
            select: (id) => editor.toggleChannel(id),
            show: (id) => void editor.setHidden(id, false),
            grab,
            nudge,
          }
        : undefined,
    }
  })

  outputs: OutputEvents = $derived.by(() => {
    const { dragging, grab, nudge } = this.#outputs
    return {
      select: (id) => this.#panel.selectGroup(id),
      menu: this.#popups.openChannelMenu,
      move: this.move,
      edit: this.#panel.editor.active ? { dragging, grab, nudge } : undefined,
    }
  })
}

/** 右鍵只是名稱選單的捷徑，鍵盤可以從名稱開啟同一個選單。 */
export const menuFromEvent = (open: Popups['openChannelMenu']) => (event: MouseEvent) => {
  const channel = (event.target as Element).closest<HTMLElement>('[data-channel], [data-group], [data-copy]')
  if (!channel) return
  event.preventDefault()
  const box = channel.getBoundingClientRect()
  // 用鍵盤開啟時沒有滑鼠位置
  const { channel: fader, group, copy } = channel.dataset
  open((fader ?? group ?? copy)!, event.clientX || box.left + 20, event.clientY || box.top + 40)
}
