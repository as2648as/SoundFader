/** 一個畫面選的排法與樣式。主視窗與系統匣小面板各有一份，互不影響。 */
import { FALLBACK_STYLE, styleWith } from '../components/fader/fallback.ts'
import { locale } from '../i18n/index.svelte.ts'
import type { Layout, Option, OptionValue } from '../layout-plugins/api.ts'
import { accepts, nearest, optionsOf, runLook, textOf } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT, fallbackOptions } from '../layout/fallback.ts'
import type { ReadyStyle } from '../style-plugins/api.ts'
import type { Widget } from '../widget-plugins/api.ts'
import type { ModuleAbility, OptionField, Settings, SettingsChange } from './api.ts'
import type { ScreenName } from './screens.ts'
import type { StyleField } from './view.ts'

/** 各自存在哪些設定。只有主視窗能替單支推桿指定樣式，所以其他畫面不看。 */
const FIELDS = {
  main: { layout: 'layout', layoutOptions: 'layoutOptions', style: 'style', styleOptions: 'styleOptions', hasOwnStyles: true },
  flyout: { layout: 'flyout', layoutOptions: 'flyoutOptions', style: 'flyoutStyle', styleOptions: 'flyoutStyleOptions', hasOwnStyles: false },
} as const satisfies Record<ScreenName, object>

/** 排法、樣式或小工具屬於哪個插件。 */
export const ownerOf = (item: string) => item.split('/')[0]

/** 由面板提供。 */
export interface LookSource {
  /** 調整中的也算在內；還沒收到核心的資料時是 null。 */
  settings: () => Settings | null
  layouts: () => readonly Layout[]
  styles: () => readonly ReadyStyle[]
  /** 依序找第一個可以用的樣式。 */
  pickStyle: (wanted: readonly string[]) => ReadyStyle
  /** 單支推桿指定的樣式；null 是跟著全部推桿。 */
  ownStyles: () => ReadonlySet<string | null>
  isWaiting: (plugin: string, ability: ModuleAbility) => boolean
  update: (change: SettingsChange | null) => void
  preview: (change: SettingsChange | null) => void
}

export class Look {
  #source: LookSource
  readonly fields: (typeof FIELDS)[ScreenName]
  /** 選的排法出錯，或顯示不了要跳到的推桿，先用備用的代替；再選一次排法時重試。 */
  #unusable = $state.raw<Layout | null>(null)

  constructor(source: LookSource, screen: ScreenName) {
    this.#source = source
    this.fields = FIELDS[screen]
  }

  // ---- 排法 ----

  /** 選的排法；插件停用、移除或載入失敗時沒有。 */
  #chosen: Layout | undefined = $derived.by(() => {
    const wanted = this.#source.settings()?.[this.fields.layout]
    return this.#source.layouts().find(({ id }) => id === wanted)
  })

  /** 使用的排法；選的不能用時一律用備用的，設定維持原樣。 */
  layout: Layout = $derived(this.#chosen && this.#chosen !== this.#unusable ? this.#chosen : FALLBACK_LAYOUT)

  /** 目前的排法的選項，已經補上預設值。備用的排法沿用被代替的排法決定的樣子。 */
  layoutOptions: Record<string, OptionValue> = $derived.by(() => {
    const saved = this.#source.settings()?.[this.fields.layoutOptions] ?? {}
    if (this.layout !== FALLBACK_LAYOUT) return optionsOf(this.layout, saved[this.layout.id])
    const replaced = this.#chosen && fallbackOptions(runLook(this.#chosen, optionsOf(this.#chosen, saved[this.#chosen.id])).look)
    return optionsOf(FALLBACK_LAYOUT, { ...replaced, ...saved[FALLBACK_LAYOUT.id] })
  })

  /** 可以改的排法選項；樣式的高度固定時，推桿高度改了也沒有作用，所以不列。 */
  get layoutFields(): Option[] {
    const { options = [] } = this.layout
    return options.filter((option) => !('measure' in option && option.measure === 'faderHeight') || this.#isStretchy)
  }

  /** 推桿的高度會跟著「推桿高度」改變。 */
  #isStretchy: boolean = $derived.by(() => {
    const horizontal = runLook(this.layout, this.layoutOptions).look.form === 'rows'
    const { size } = styleWith(this.style, 'full').full
    const [auto, fixed] = [null, 100].map(
      (fixed) => size({ master: false, horizontal, place: 'group', iconOnly: false, fixed, titleWidth: 0, soloSpace: true }).natural[1],
    )
    return auto !== fixed
  })

  /** 排法會依輸出的折疊狀態顯示。 */
  get folds() {
    const { layout } = this
    return 'arrange' in layout || layout.folds === true
  }

  /** 選的排法還在載入，這時先不要顯示。 */
  get layoutPending(): boolean {
    const wanted = this.#source.settings()?.[this.fields.layout]
    return wanted !== undefined && this.#chosen === undefined && this.#source.isWaiting(ownerOf(wanted), 'layouts')
  }

  /** 先改用備用的排法，不改變使用者選的；已經是備用的時回傳 false。 */
  showFallback(): boolean {
    if (this.layout === FALLBACK_LAYOUT) return false
    this.#unusable = this.layout
    return true
  }

  /** 自己畫的排法不能用了，改用備用的；第一次回傳 true，要告訴使用者。 */
  viewFailed(view: Layout, reason: unknown): boolean {
    console.warn(`排法 ${view.id} 發生錯誤`, reason)
    if (this.#unusable === view) return false
    this.#unusable = view
    return true
  }

  /** 再試一次選的排法。 */
  retry() {
    this.#unusable = null
  }

  chooseLayout = (layout: string) => this.#source.update({ [this.fields.layout]: layout })

  /** 改目前這種排法的選項，每種排法各記一份；沒有宣告或值不對時不改。 */
  setLayoutOption = (key: string, value: OptionValue) => this.#source.update(optionChange(this.fields.layoutOptions, this.layout, key, value))
  previewLayoutOption = (key: string, value: OptionValue) => this.#source.preview(optionChange(this.fields.layoutOptions, this.layout, key, value))

  /** 目前這一種的選項全部還原，其他種不變。 */
  resetLayout = () => this.#source.update({ [this.fields.layoutOptions]: { [this.layout.id]: null } })

  // ---- 樣式 ----

  /** 依序要用哪一種；`own` 是單獨指定的。 */
  #wantedStyles(own: string | null): string[] {
    const shared = this.#source.settings()?.[this.fields.style]
    return [this.fields.hasOwnStyles ? own : null, shared].filter((id) => id != null)
  }

  /** 一支推桿的樣式；`own` 是單獨指定的，null 是跟著全部推桿。選的不能用時用備用的。 */
  styleFor = (own: string | null): ReadyStyle => this.#source.pickStyle(this.#wantedStyles(own))

  /** 全部推桿的樣式。 */
  get style(): ReadyStyle {
    return this.styleFor(null)
  }

  /** 使用推桿樣式；自己畫推桿外觀的排法不用。 */
  get usesStyles(): boolean {
    const { layout } = this
    return 'arrange' in layout || layout.faders !== 'own'
  }

  /** 編輯一支推桿的樣式需要的內容；`own` 是單獨指定的，null 是用全部推桿的那一種。 */
  styleField = (own: string | null): StyleField => {
    const styles = [...this.#source.styles()]
    const say = ({ name }: ReadyStyle) => textOf(name, locale.current)
    const used = this.styleFor(own)
    const chosen = styles.find(({ id }) => id === own)
    return {
      styles,
      used: used.id,
      unusable: own === null || own === used.id ? null : { name: chosen ? say(chosen) : own, used: say(used) },
      shared: say(this.style),
    }
  }

  /** 每種樣式的選項各記一份，使用同一種樣式的推桿都相同。 */
  #styleOptions = $derived.by(() => {
    const saved = this.#source.settings()?.[this.fields.styleOptions] ?? {}
    const known = new Map([...this.#source.styles(), FALLBACK_STYLE].map((style) => [style, optionsOf(style, saved[style.id])]))
    return (style: ReadyStyle) => known.get(style) ?? optionsOf(style)
  })

  styleOptionsOf = (style: ReadyStyle) => this.#styleOptions(style)

  /** 選的樣式還在載入，這時先不要顯示推桿。 */
  get stylePending(): boolean {
    return [...this.#source.ownStyles()].some((own) => {
      const wanted = this.#wantedStyles(own)
      const found = wanted.indexOf(this.styleFor(own).id)
      return (found < 0 ? wanted : wanted.slice(0, found)).some((id) => this.#source.isWaiting(ownerOf(id), 'styles'))
    })
  }

  chooseStyle = (style: string) => this.#source.update({ [this.fields.style]: style })

  /** 改全部推桿目前這種樣式的選項；每種樣式各記一份。 */
  setStyleOption = (key: string, value: OptionValue) => this.#source.update(optionChange(this.fields.styleOptions, this.style, key, value))
  previewStyleOption = (key: string, value: OptionValue) => this.#source.preview(optionChange(this.fields.styleOptions, this.style, key, value))

  resetStyle = () => this.#source.update({ [this.fields.styleOptions]: { [this.style.id]: null } })
}

/** 只改一個選項；沒有宣告或值不對時什麼都不改。 */
export function optionChange(saved: OptionField, { id, options }: Pick<Widget, 'id' | 'options'>, key: string, value: OptionValue): SettingsChange | null {
  const option = options?.find((one) => one.id === key)
  if (!option || !accepts(option, value)) {
    console.warn(`${id} 的選項 ${key} 不能設成`, value)
    return null
  }
  const fitted = option.type === 'number' && typeof value === 'number' ? nearest(option, value) : value
  return { [saved]: { [id]: { [key]: fitted } } }
}
