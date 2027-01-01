/** 內建的排法。新增一種時寫好資料夾並加到清單：只算位置的加到 arranged.ts，自己畫主畫面的加到這裡。 */
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import type { ViewLayout } from '../../ui/layout-plugins/view.ts'
import arranged from './arranged.ts'
import { flyout } from './flyout/index.ts'
import { list } from './list/index.ts'
import { tabs } from './tabs/index.ts'

export default [list, tabs, ...arranged, flyout] satisfies (LayoutPlugin | ViewLayout)[]
