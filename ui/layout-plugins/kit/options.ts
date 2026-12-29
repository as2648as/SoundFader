/** 常用的選項宣告。只是產生一般的選項，主程式不認得它們的意思，自己寫成一樣的內容也可以。 */
import type { Direction, Look, Option, OptionValue } from '../api.ts'

type Options = Readonly<Record<string, OptionValue>>

/** 直向是操作區的高度，橫向是整列；再小就不好操作。 */
const HEIGHTS = { vertical: { min: 80, max: 600 }, horizontal: { min: 46, max: 110 } }

/** 直向或橫向，也放在工具列。 */
export const direction = (initial: Direction): Option => ({
  key: 'direction',
  label: { en: 'Direction', 'zh-TW': '方向', 'zh-CN': '方向', ja: '向き' },
  type: 'choice',
  bar: true,
  choices: [
    {
      value: 'vertical',
      label: { en: 'Vertical', 'zh-TW': '直向', 'zh-CN': '纵向', ja: '縦' },
      icon: 'M4 2v12M8 2v12M12 2v12M2.5 10h3M6.5 5h3M10.5 8h3',
    },
    {
      value: 'horizontal',
      label: { en: 'Horizontal', 'zh-TW': '橫向', 'zh-CN': '横向', ja: '横' },
      icon: 'M2 4h12M2 8h12M2 12h12M10 2.5v3M5 6.5v3M8 10.5v3',
    },
  ],
  default: initial,
})

/** 推桿高度，預設依空間調整；直向與橫向各記一份。要和 {@link direction} 一起使用。 */
export const faderHeight = (): Option[] =>
  (['vertical', 'horizontal'] as const).map((value) => ({
    key: `${value}Height`,
    label: { en: 'Fader height', 'zh-TW': '推桿高度', 'zh-CN': '推子高度', ja: 'フェーダーの高さ' },
    type: 'number',
    ...HEIGHTS[value],
    step: 1,
    unit: 'px',
    default: 'auto',
    auto: { en: 'Fill the window automatically', 'zh-TW': '自動填滿視窗', 'zh-CN': '自动填满窗口', ja: 'ウィンドウに合わせる' },
    measure: 'faderHeight',
    when: { direction: value },
  }))

/** 直向的推桿在群組裡靠哪一邊，編輯版面時也放在工具列。要和 {@link direction} 一起使用。 */
export const faderAlign = (): Option => ({
  key: 'faderAlign',
  label: { en: 'Fader alignment', 'zh-TW': '推桿對齊', 'zh-CN': '推子对齐', ja: 'フェーダーの配置' },
  type: 'choice',
  bar: 'edit',
  choices: [
    { value: 'left', label: { en: 'Left', 'zh-TW': '靠左', 'zh-CN': '靠左', ja: '左寄せ' }, icon: 'M2 2v12M4.5 4.5H7v7H4.5zM9.5 4.5H12v7H9.5z' },
    { value: 'center', label: { en: 'Center', 'zh-TW': '置中', 'zh-CN': '居中', ja: '中央' }, icon: 'M8 1.5v13M3 4.5h2.5v7H3zM10.5 4.5H13v7h-2.5z' },
    { value: 'right', label: { en: 'Right', 'zh-TW': '靠右', 'zh-CN': '靠右', ja: '右寄せ' }, icon: 'M14 2v12M4 4.5h2.5v7H4zM9 4.5h2.5v7H9z' },
  ],
  default: 'center',
  when: { direction: 'vertical' },
})

export const directionOf = (options: Options) => options.direction as Direction

/** 使用者固定的推桿高度；null 是依空間調整。 */
export const heightOf = (options: Options): number | null => {
  const height = options[`${directionOf(options)}Height`]
  return typeof height === 'number' ? height : null
}

/** 用了上面的選項時，把這個當成排法的 `look`。 */
export const look = (options: Options): Look => ({
  form: directionOf(options) === 'vertical' ? 'strips' : 'rows',
  align: options.faderAlign as Look['align'],
  faderHeight: heightOf(options),
})
