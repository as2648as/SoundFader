import { createContext } from 'svelte'
import type { MeterBoard } from '../state/meters.ts'

/** 音量表的來源由外層提供，設定頁的預覽可以換成固定的電平。 */
export const [useMeters, provideMeters] = createContext<MeterBoard>()
