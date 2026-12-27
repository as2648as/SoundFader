import type { Window } from '@tauri-apps/api/window'

/** 標題列的按鈕與最大化狀態。 */
export class WindowState {
  maximized = $state(false)
  #window: Window

  constructor(window: Window) {
    this.#window = window
    const update = async () => {
      this.maximized = await window.isMaximized()
    }
    addEventListener('resize', update)
    void update()
  }

  minimize = () => this.#window.minimize()
  toggleMaximize = () => this.#window.toggleMaximize()
  close = () => this.#window.close()
}
