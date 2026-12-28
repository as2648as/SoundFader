/** 檢查用的頁面提供給 scripts/check-styles.ts 的接口，以及舞台上的一種情況。 */
import type { ChannelView } from '../../state/view.ts'
import type { FaderStyleProps, Place, ReadyStyle } from '../api.ts'

export interface Scene {
  /** 不重複；換成新的名稱就會重新建立。 */
  name: string
  style: ReadyStyle
  options: FaderStyleProps['options']
  channel: ChannelView
  horizontal: boolean
  place: Place
  width: number
  height: number
}

export interface StyleCheckPage {
  /** 載入模組，傳回每種樣式的名稱；`null` 是主程式的備用樣式。 */
  load(plugin: string, code: string | null): Promise<string[]>
  /** 每一項檢查的名稱。 */
  names(): string[]
  /** 傳回找到的問題。 */
  run(style: number, check: number): Promise<string[]>
  /** 每次只改一個選項的各種組合。 */
  optionNames(style: number): string[]
  prepareMeters(style: number, options: string): Promise<void>
  /** 更新幾次音量，每次都等畫面畫好。 */
  moveMeters(times: number): Promise<void>
  /** 系統關閉動畫、音量也沒有改變時，畫面有沒有變化。 */
  checkStill(style: number): Promise<string[]>
}

declare global {
  interface Window {
    styleCheck: StyleCheckPage
  }
}
