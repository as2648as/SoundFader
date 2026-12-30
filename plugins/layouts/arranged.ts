/** 內建的排法裡只算位置的，依畫面上的順序；寫法見 docs/layout-plugins.md。只做計算，所以也能放在 Web Worker 執行。 */
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { flow } from './flow/index.ts'
import { grid } from './grid/index.ts'

export default [flow, grid] satisfies LayoutPlugin[]
