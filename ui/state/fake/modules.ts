import basicStyles from 'virtual:basic-styles'
import builtin from '../../../plugins/layouts/layouts.ts'
import type { LayoutPlugin } from '../../layout-plugins/api.ts'
import type { ReadyStyle } from '../../style-plugins/api.ts'
import type { ImportModule } from '../modules.svelte.ts'
import { LAYOUTS, STYLES } from './data.ts'

interface Added {
  /** 接在內建排法的後面。 */
  layouts?: readonly LayoutPlugin[]
  /** 接在內建樣式的後面。 */
  styles?: readonly ReadyStyle[]
  /** 外部插件提供的。 */
  external?: { layouts?: readonly LayoutPlugin[]; styles?: readonly ReadyStyle[] }
}

/** 不需要主程式，直接使用內建的排法與樣式。 */
export const fakeModules =
  ({ layouts = [], styles = [], external = {} }: Added = {}): ImportModule =>
  async (plugin, ability) => {
    if (plugin === LAYOUTS) return { default: [...builtin, ...layouts] }
    if (plugin === STYLES) return { default: [...basicStyles, ...styles] }
    return { default: external[ability] ?? [] }
  }
