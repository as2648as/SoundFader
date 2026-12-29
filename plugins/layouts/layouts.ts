/** 內建的排法，依畫面上的順序。新增一種時寫好資料夾並加到這裡，寫法見 docs/layout-plugins.md。 */
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { fill } from './fill/index.ts'
import { grid } from './grid/index.ts'
import { pack } from './pack/index.ts'
import { rail } from './rail/index.ts'
import { side } from './side/index.ts'

export default [pack, fill, side, rail, grid] satisfies LayoutPlugin[]
