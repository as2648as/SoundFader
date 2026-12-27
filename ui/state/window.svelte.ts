import { Channel, invoke } from '@tauri-apps/api/core'
import type { Window } from '@tauri-apps/api/window'

/** 主程式通知的內容，見 app/src/desktop.rs。 */
type WindowEvent = { type: 'closing' }

/** 視窗的按鈕、最大化狀態，以及第一次關閉的說明。 */
export class WindowState {
  maximized = $state(false)
  closing = $state(false)
  #window: Window

  constructor(window: Window) {
    this.#window = window
    const update = async () => {
      this.maximized = await window.isMaximized()
    }
    addEventListener('resize', update)
    void update()

    const channel = new Channel<WindowEvent>()
    channel.onmessage = () => (this.closing = true)
    void invoke('window_events', { channel })
  }

  minimize = () => this.#window.minimize()
  toggleMaximize = () => this.#window.toggleMaximize()
  close = () => this.#window.close()
  leave = (how: 'tray' | 'quit') => void invoke('leave', { how })
}
