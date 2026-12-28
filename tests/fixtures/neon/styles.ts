/** 測試用的外部樣式，用 Svelte 寫成並由建置工具打包。打開「故障」後，靜音時會拋出錯誤。 */
import type { FaderStyle } from '../../../ui/style-plugins/api.ts'
import Neon from './Neon.svelte'

export default [
  {
    api: 1,
    id: 'neon',
    name: { en: 'Neon' },
    options: [{ key: 'breaks', label: { en: 'Breaks' }, type: 'toggle', default: false }],
    size: ({ horizontal }) => (horizontal ? { min: [200, 40], natural: [320, 40] } : { min: [70, 190], natural: [90, 240] }),
    component: Neon,
  },
] satisfies FaderStyle[]
