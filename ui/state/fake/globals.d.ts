import type { Layout, OptionValue } from '../../layout-plugins/api.ts'
import type { ReadyStyle } from '../../style-plugins/api.ts'
import type { Widget } from '../../widget-plugins/api.ts'
import type { Panel } from '../panel.svelte.ts'
import type { Opening } from '../window.svelte.ts'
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
    extraLayouts?: Layout[]
    /** 外部插件提供的排法。 */
    externalLayouts?: Layout[]
    /** 外部插件提供的樣式。 */
    externalStyles?: ReadyStyle[]
    /** 外部插件提供的小工具。 */
    externalWidgets?: Widget[]
    /** 全部推桿改用內建的一種樣式，並改它的選項。 */
    useStyle: (key: string, options?: Record<string, OptionValue>) => void
    /** 主視窗的按鈕與從小面板叫出後要做的事。 */
    controls: { opening: Opening | null; previewing: boolean }
    /** 小面板對主程式的要求，依序。 */
    flyout: unknown[][]
    /** 關閉視窗後怎麼離開。 */
    left?: 'tray' | 'quit'
  }
}
