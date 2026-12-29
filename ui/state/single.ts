/**
 * 「單一輸出」是內建的排法，但工具列按鈕與選項暫時仍用原本的全域設定。
 * 只有這裡把兩者對起來；方向等設定改成排法的選項後，這個檔案就可以刪除。
 */
import type { OptionValue } from '../layout-plugins/api.ts'
import type { Settings, SettingsChange } from './api.ts'

export const SINGLE_LAYOUT = 'soundfader.layouts/single'

/** 會列在總覽的選單、插件頁，以及提供給 AI 的排法。 */
export const isListed = ({ id }: { id: string }) => id !== SINGLE_LAYOUT

export const singleOptions = ({ directions, align, outputPosition, outputListWidth }: Settings): Record<string, OptionValue> => ({
  direction: directions.single,
  align,
  outputs: outputPosition,
  listWidth: outputListWidth,
})

/** 改「單一輸出」的一個選項，要改哪個設定。值已經依排法的宣告檢查過。 */
export const singleChange = (key: string, value: OptionValue): SettingsChange =>
  ({
    direction: { directions: { single: value } },
    align: { align: value },
    outputs: { outputPosition: value },
    listWidth: { outputListWidth: value },
  })[key] as SettingsChange
