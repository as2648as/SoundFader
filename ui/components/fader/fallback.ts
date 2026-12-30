import type { CompactForm, FullForm, Place, Ready, ReadyStyle } from '../../style-plugins/api.ts'
import { barSize } from '../../style-plugins/kit/bar-size.ts'
import { SMALL_KNOB } from '../../style-plugins/kit/small-knob.ts'
import { readyStyles } from '../../style-plugins/ready.svelte.ts'
import Fallback from './Fallback.svelte'

const NAME = { en: 'Basic', 'zh-TW': '基本樣式', 'zh-CN': '基本样式', ja: '基本スタイル' }

/** 備用的樣式。只有一種、沒有選項，不列在選單。 */
export const [FALLBACK_STYLE]: ReadyStyle[] = readyStyles([
  { api: 1, id: 'soundfader.app/fallback', name: NAME, solo: 'button', full: { size: barSize, component: Fallback }, compact: SMALL_KNOB },
])

type With<Form extends 'full' | 'compact'> = ReadyStyle & Required<Pick<ReadyStyle, Form>>

const has = <Form extends 'full' | 'compact'>(style: ReadyStyle, form: Form): style is With<Form> => style[form] !== undefined

/** 實際用哪一種樣式畫這種形式：樣式沒有提供的，由備用的樣式補上。 */
export const styleWith = <Form extends 'full' | 'compact'>(style: ReadyStyle, form: Form): With<Form> =>
  has(style, form) ? style : (FALLBACK_STYLE as With<Form>)

export function formAt(style: ReadyStyle, place: Place): Ready<FullForm> | Ready<CompactForm> {
  return place === 'compact' ? styleWith(style, 'compact').compact : styleWith(style, 'full').full
}
