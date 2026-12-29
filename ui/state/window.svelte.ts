import { Channel, invoke } from '@tauri-apps/api/core'
import type { Window } from '@tauri-apps/api/window'

/** 主程式通知的內容，見 app/src/desktop.rs。 */
type WindowEvent =
  | { type: 'closing' }
  | { type: 'moved'; x: number; y: number }
  | { type: 'wallpaper' }
  | { type: 'check' }
  | { type: 'quitting' }

interface Handlers {
  moved: (origin: { x: number; y: number }) => void
  /** 桌布或螢幕可能改變了。 */
  wallpaper: () => void
  /** 送完還沒送出的操作。 */
  flush: () => Promise<void>
}

/** 視窗的按鈕、最大化狀態，以及第一次關閉的說明。 */
export class WindowState {
  maximized = $state(false)
  closing = $state(false)
  #window: Window

  constructor(window: Window, handlers: Handlers) {
    this.#window = window
    const update = async () => {
      this.maximized = await invoke<boolean>('is_maximized')
    }
    addEventListener('resize', update)
    void update()

    const channel = new Channel<WindowEvent>()
    channel.onmessage = (event) => {
      if (event.type === 'closing') this.closing = true
      else if (event.type === 'moved') handlers.moved(event)
      else if (event.type === 'wallpaper') handlers.wallpaper()
      else if (event.type === 'check') void invoke('page_alive')
      else void handlers.flush().finally(() => invoke('page_flushed'))
    }
    void invoke('window_events', { channel })
  }

  minimize = () => this.#window.minimize()
  toggleMaximize = () => this.#window.toggleMaximize()
  close = () => this.#window.close()
  leave = (how: 'tray' | 'quit') => void invoke('leave', { how })
}
