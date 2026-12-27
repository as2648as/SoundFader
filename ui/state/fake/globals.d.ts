import type { Panel } from '../panel.svelte.ts'
import type { FakeCore, StillLevels } from './core.ts'

declare global {
  /** 預覽頁提供給測試的入口。 */
  interface Window {
    fakeCore: FakeCore
    panel: Panel
    stillLevels?: StillLevels
  }
}
