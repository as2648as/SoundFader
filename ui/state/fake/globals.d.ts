import type { Panel } from '../panel.svelte.ts'
import type { FakeCore, StillLevels } from './core.ts'
import type { FakeScenery } from './scenery.ts'

declare global {
  /** 預覽頁提供給測試的入口。 */
  interface Window {
    fakeCore: FakeCore
    fakeScenery: FakeScenery
    panel: Panel
    stillLevels?: StillLevels
    /** 關閉視窗後怎麼離開。 */
    left?: 'tray' | 'quit'
  }
}
