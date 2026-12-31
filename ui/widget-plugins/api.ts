/**
 * 狀態列小工具的接口，第 1 版。
 *
 * 只有型別，插件用 `import type` 匯入。小工具可以用任何框架寫：主程式只呼叫 `mount`，
 * 之後的資料、操作與現成零件都從 `host` 取得，和自己畫的排法是同一份接口。
 */
import type { Option, OptionValue, Text } from '../layout-plugins/api.ts'
import type { Host } from '../layout-plugins/view.ts'

export interface Widget {
  api: 1
  /** 小寫英數與連字號，存檔用，發布後不可更改。 */
  id: string
  name: Text
  /** 主程式依宣告畫出選項，不認得它們的意思。 */
  options?: Option[]
  /** 預設不顯示；使用者選過要不要顯示之後，以使用者的為準。 */
  hidden?: boolean
  /** 畫進 `target`：高 24 px，最寬 260 px。返回時畫面要已經出現。沒有顯示時不會呼叫。 */
  mount(target: HTMLElement, props: WidgetProps, onerror: (error: unknown) => void): MountedWidget
}

export interface WidgetProps {
  host: Host
  /** 目前的選項，已經補上預設值並檢查過。 */
  options: Record<string, OptionValue>
}

export interface MountedWidget {
  /** `host` 的資料或選項改變時呼叫。沒有改變的部分和上一次是同一個物件，可以用 `===` 比較。 */
  update(props: WidgetProps): void
  /** 不再顯示時呼叫。零件與音量表由主程式清除，自己加的計時器與監聽要自己清除。 */
  unmount(): void
}
