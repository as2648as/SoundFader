import type { LayoutPlugin } from '../../layout-plugins/api.ts'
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
    /** 測試用的排法，接在內建的後面；要在頁面開啟前設定。 */
    extraLayouts?: LayoutPlugin[]
    /** 外部插件提供的排法。 */
    externalLayouts?: LayoutPlugin[]
    /** 關閉視窗後怎麼離開。 */
    left?: 'tray' | 'quit'
  }
}
