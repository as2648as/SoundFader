/** 目前的鍵盤配置，用來把按鍵的位置換成鍵帽上的字。 */
import { labelOf, type KeyboardLayout } from './keys.ts'

/** WebView2 有這個接口，型別定義還沒有。 */
interface Keyboard {
  getLayoutMap(): Promise<KeyboardLayout>
}

let layout = $state.raw<KeyboardLayout | null>(null)

/** 開啟時，以及使用者可能在別的地方換過配置後呼叫。拿不到時用美式鍵盤的字。 */
export async function readKeyboard() {
  const { keyboard } = navigator as Navigator & { keyboard?: Keyboard }
  try {
    layout = (await keyboard?.getLayoutMap()) ?? null
  } catch (error) {
    console.warn('無法取得鍵盤配置', error)
  }
}

export const keysLabel = (keys: string): string => labelOf(keys, layout)

/** 在說明後面加上快捷鍵。 */
export const withKeys = (text: string, keys: string | null | undefined): string =>
  keys ? `${text} (${keysLabel(keys)})` : text
