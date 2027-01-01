import type { ViewLayout } from '../../../ui/layout-plugins/view.ts'
import { direction, faderAlign, faderHeight, faderWidth, look } from '../../../ui/layout-plugins/kit/options.ts'
import Tabs from './Tabs.svelte'

/** 分頁：上方一排輸出的名稱，按哪個就看哪個。 */
export const tabs: ViewLayout = {
  api: 1,
  id: 'tabs',
  name: { en: 'Tabs', 'zh-TW': '分頁', 'zh-CN': '标签页', ja: 'タブ' },
  icon: 'M1 1h9v4H1zM12 1h9v4h-9zM23 1h10v4H23zM1 7h32v14H1z',
  options: [direction('vertical'), faderWidth(), ...faderHeight(), faderAlign()],
  pads: 'own',
  look,
  component: Tabs,
}
