import { Channel, invoke } from '@tauri-apps/api/core'
import type { Window } from '@tauri-apps/api/window'
import type { Jump } from './api.ts'

/** 從系統匣的小面板叫出主視窗後要做的事。 */
export type Opening = { type: 'edit'; id?: string } | { type: 'jump'; target: Jump }

/** 主程式通知的內容，見 app/src/desktop.rs。 */
type WindowEvent =
  | { type: 'closing' }
  | { type: 'opening'; opening: Opening }
  | { type: 'moved'; x: number; y: number }
  | { type: 'wallpaper' }
  | { type: 'placed'; top: boolean }
  | { type: 'previewing'; on: boolean }
  | { type: 'check' }
  | { type: 'quitting' }

/** 接收通知；每個視窗都要回覆主程式的詢問，`flush` 送完還沒送出的操作。 */
function listen(flush: () => Promise<void>, received: (event: WindowEvent) => void) {
  const channel = new Channel<WindowEvent>()
  channel.onmessage = (event) => {
    if (event.type === 'check') void invoke('page_alive')
    else if (event.type === 'quitting') void flush().finally(() => invoke('page_flushed'))
    else received(event)
  }
  void invoke('window_events', { channel })
}

interface Handlers {
  moved: (origin: { x: number; y: number }) => void
  /** 桌布或螢幕可能改變了。 */
  wallpaper: () => void
  /** 送完還沒送出的操作。 */
  flush: () => Promise<void>
}

/** 在主視窗調整小面板時，打開真的小面板來看。 */
export interface FlyoutPreview {
  readonly previewing: boolean
  preview: (on: boolean) => void
  keepPreview: (keep: boolean) => void
}

/** 主視窗的按鈕、最大化狀態，以及第一次關閉的說明。 */
export class WindowState {
  maximized = $state(false)
  closing = $state(false)
  opening = $state.raw<Opening | null>(null)
  /** 系統匣的小面板開著。 */
  previewing = $state(false)
  #window: Window

  constructor(window: Window, handlers: Handlers) {
    this.#window = window
    const update = async () => {
      this.maximized = await invoke<boolean>('is_maximized')
    }
    addEventListener('resize', update)
    void update()

    listen(handlers.flush, (event) => {
      if (event.type === 'closing') this.closing = true
      else if (event.type === 'opening') this.opening = event.opening
      else if (event.type === 'previewing') this.previewing = event.on
      else if (event.type === 'moved') handlers.moved(event)
      else if (event.type === 'wallpaper') handlers.wallpaper()
    })
  }

  minimize = () => this.#window.minimize()
  toggleMaximize = () => this.#window.toggleMaximize()
  close = () => this.#window.close()
  leave = (how: 'tray' | 'quit') => void invoke('leave', { how })
  /** 打開或收起小面板，焦點留在主視窗；結果由 `previewing` 得知。 */
  preview = (on: boolean) => void invoke('preview_flyout', { on })
  /** 正在調整小面板，使用主視窗時不要收起它；改成 false 時收起。 */
  keepPreview = (keep: boolean) => void invoke('keep_flyout', { keep })
}

/** 系統匣小面板的視窗，見 app/src/flyout.rs。 */
export class FlyoutState {
  top = $state(false)

  constructor(flush: () => Promise<void>) {
    listen(flush, (event) => {
      if (event.type === 'placed') this.top = event.top
    })
  }

  open = (opening?: Opening) => void invoke('open_main', { opening })
  close = () => void invoke('close_flyout')
  cover = (height: number | null) => void invoke('cover_flyout', { height })
}
