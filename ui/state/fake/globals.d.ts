import type { Panel } from '../panel.svelte.ts'
import type { FakeCore, StillLevels } from './core.ts'

declare global {
  /** 預覽頁提供給測試的入口。 */
  interface Window {
    fakeCore: FakeCore
    panel: Panel
    stillLevels?: StillLevels
    /** 關閉視窗後怎麼離開。 */
    left?: 'tray' | 'quit'
  }
}
