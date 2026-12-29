import basicLayouts from 'virtual:basic-layouts'
import basicStyles from 'virtual:basic-styles'
import type { Layout } from '../../layout-plugins/api.ts'
import type { ReadyStyle } from '../../style-plugins/api.ts'
import type { Widget } from '../../widget-plugins/api.ts'
import type { ImportModule } from '../modules.svelte.ts'
import { LAYOUTS, STYLES } from './data.ts'

interface Added {
  /** 接在內建排法的後面。 */
  layouts?: readonly Layout[]
  /** 接在內建樣式的後面。 */
  styles?: readonly ReadyStyle[]
  /** 外部插件提供的。 */
  external?: { layouts?: readonly Layout[]; styles?: readonly ReadyStyle[]; widgets?: readonly Widget[] }
}

/** 不需要主程式，直接使用內建的排法與樣式。 */
export const fakeModules =
  ({ layouts = [], styles = [], external = {} }: Added = {}): ImportModule =>
  async (plugin, ability) => {
    if (plugin === LAYOUTS) return { default: [...basicLayouts, ...layouts] }
    if (plugin === STYLES) return { default: [...basicStyles, ...styles] }
    return { default: external[ability] ?? [] }
  }
