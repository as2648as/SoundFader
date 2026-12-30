import { createContext } from 'svelte'
import type { MeterBoard } from '../state/meters.ts'
import type { FaderMove } from './fader-move.svelte.ts'

/** 音量表的來源由外層提供，設定頁的預覽可以換成固定的電平。 */
export const [useMeters, provideMeters] = createContext<MeterBoard>()

/** 主畫面與小工具共用一份，才不會同時拖曳兩支推桿。 */
export const [useFaderMove, provideFaderMove] = createContext<FaderMove>()
