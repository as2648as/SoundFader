import type { CompactForm } from '../api.ts'
import SmallKnob from './SmallKnob.svelte'

/** 精簡形式的小旋鈕：內建的樣式都用它，樣式沒有提供精簡形式時也用它。 */
export const SMALL_KNOB: CompactForm = { size: { min: [28, 28], natural: [28, 28] }, component: SmallKnob }
