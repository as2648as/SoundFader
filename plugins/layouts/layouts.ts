/** 內建的排法。新增一種時寫好資料夾並加到清單：只算位置的加到 arranged.ts，自己畫主畫面的加到這裡。 */
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import type { ViewLayout } from '../../ui/layout-plugins/view.ts'
import arranged from './arranged.ts'
import { single } from './single/index.ts'

export default [single, ...arranged] satisfies (LayoutPlugin | ViewLayout)[]
