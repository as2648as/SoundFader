import type { ReadyStyle } from '../../style-plugins/api.ts'
import { barSize } from '../../style-plugins/kit/bar-size.ts'
import { readyStyles } from '../../style-plugins/ready.svelte.ts'
import Fallback from './Fallback.svelte'

/** 備用的樣式。只有一種、沒有選項，不列在選單。 */
export const [FALLBACK_STYLE]: ReadyStyle[] = readyStyles([
  { api: 1, id: 'soundfader.app/fallback', name: { en: 'Basic' }, size: barSize, component: Fallback },
])
