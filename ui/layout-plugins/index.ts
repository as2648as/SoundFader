/** 總覽有哪些排法。新增一種時寫好資料夾並加到這裡，不必改其他地方；寫法見 docs/layout-plugins.md。 */
import type { LayoutPlugin } from './api.ts'
import { fill } from './fill/index.ts'
import { pack } from './pack/index.ts'
import { side } from './side/index.ts'

/** 依畫面上的順序。 */
export const LAYOUT_PLUGINS: readonly LayoutPlugin[] = [pack, fill, side]

/** 存檔的代號不認得時使用；和核心的預設值相同。 */
export const DEFAULT_LAYOUT = fill

/** 其他排法算不出正確的結果時使用。 */
export const FALLBACK_LAYOUT = pack
