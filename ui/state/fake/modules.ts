import builtin from '../../../plugins/layouts/layouts.ts'
import type { LayoutPlugin } from '../../layout-plugins/api.ts'
import type { ImportModule } from '../modules.svelte.ts'
import { LAYOUTS } from './data.ts'

/** 不需要主程式，直接使用內建排法的原始碼；`extra` 接在後面，`external` 是外部插件提供的。 */
export const fakeModules =
  (extra: readonly LayoutPlugin[] = [], external: readonly LayoutPlugin[] = []): ImportModule =>
  async (plugin) => ({ default: plugin === LAYOUTS ? [...builtin, ...extra] : external })
