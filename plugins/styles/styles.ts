/** 內建的推桿樣式，依畫面上的順序。新增一種時寫好元件並加到這裡，寫法見 docs/style-plugins.md。 */
import type { FaderStyle } from '../../ui/style-plugins/api.ts'
import { barSize } from '../../ui/style-plugins/kit/bar-size.ts'
import { ALERTS, EFFECTS } from '../../ui/style-plugins/kit/effects.ts'
import { SMALL_KNOB } from '../../ui/style-plugins/kit/small-knob.ts'
import { TITLE } from '../../ui/style-plugins/kit/title.ts'
import Beside from './bar/Beside.svelte'
import Inside from './bar/Inside.svelte'
import MeterFirst from './bar/MeterFirst.svelte'
import { BAR_OPTIONS, METER_OPTIONS } from './bar/options.ts'
import Knob from './knob/Knob.svelte'
import { knobSize } from './knob/size.ts'

export default [
  {
    api: 1,
    id: 'inside',
    name: { en: 'Meter inside', 'zh-TW': '音量表在內', 'zh-CN': '电平表在内', ja: 'メーター内蔵' },
    options: BAR_OPTIONS,
    previews: [ALERTS],
    solo: 'button',
    full: { size: barSize, component: Inside },
    compact: SMALL_KNOB,
  },
  {
    api: 1,
    id: 'beside',
    name: { en: 'Separate', 'zh-TW': '分開', 'zh-CN': '分开', ja: '分離' },
    options: BAR_OPTIONS,
    previews: [ALERTS],
    solo: 'button',
    full: { size: barSize, component: Beside },
    compact: SMALL_KNOB,
  },
  {
    api: 1,
    id: 'meter',
    name: { en: 'Meter first', 'zh-TW': '音量表為主', 'zh-CN': '电平表为主', ja: 'メーター主体' },
    options: METER_OPTIONS,
    previews: [ALERTS],
    solo: 'button',
    full: { size: barSize, component: MeterFirst },
    compact: SMALL_KNOB,
  },
  {
    api: 1,
    id: 'knob',
    name: { en: 'Knob', 'zh-TW': '旋鈕', 'zh-CN': '旋钮', ja: 'ノブ' },
    options: [TITLE, EFFECTS],
    previews: [ALERTS],
    solo: 'button',
    full: { size: knobSize, component: Knob },
    compact: SMALL_KNOB,
  },
] satisfies FaderStyle[]
