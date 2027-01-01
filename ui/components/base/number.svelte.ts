/** 滑桿與數字框的操作，每一個數字欄位共用：調整中只預覽，停下後才存一次。 */
import { untrack } from 'svelte'
import type { Attachment } from 'svelte/attachments'
import { nearest } from '../../layout/arranging.ts'
import { notchesOf } from '../../layout/wheel.ts'

export interface NumberSetting {
  /** 目前的值；自動而且不知道實際的數字時沒有。 */
  value: number | undefined
  /** 沒有目前的值時，滾輪從哪裡開始；沒寫時是最小值。 */
  start?: () => number | undefined
  min: number
  max: number
  step?: number
  /** 調整中的數字，先讓使用者看到效果；沒寫時只有欄位自己的數字改變。 */
  onpreview?: (value: number) => void
  onchange: (value: number) => void
}

/** 超過這麼多格時，滑桿移動一點就差太多，只用數字框；滾輪也一次只動一格。 */
const MOST_STEPS = 1000
/** 滾輪一格大約是範圍的幾分之一。 */
const NOTCHES = 50
/** 停下這麼久才存。 */
const REST_MS = 300

type Typed = Event & { currentTarget: HTMLInputElement }

/** 在元件建立時呼叫。 */
export class NumberControl {
  #setting: () => NumberSetting
  /** 調整中，或已經存了、還沒收到新的值的數字。 */
  #draft = $state.raw<number>()
  #timer: number | undefined
  /** 還不到一格的滾動量。 */
  #rest = 0

  constructor(setting: () => NumberSetting) {
    this.#setting = setting
    $effect(() => {
      void setting().value
      untrack(() => {
        if (this.#timer === undefined) this.#draft = undefined
      })
    })
  }

  /** 欄位要顯示的數字。 */
  get value(): number | undefined {
    return this.#draft ?? this.#setting().value
  }

  get hasSlider(): boolean {
    const { min, max, step = 1 } = this.#setting()
    return (max - min) / step <= MOST_STEPS
  }

  /** 滑桿的 `oninput`。 */
  slide = ({ currentTarget }: Typed) => this.#preview(currentTarget.valueAsNumber)

  /** 滑桿的 `onchange`。 */
  drop = ({ currentTarget }: Typed) => this.#save(currentTarget.valueAsNumber)

  /** 數字框的 `onchange`。超出範圍時套用上下限並對齊間隔，看不懂的內容還原成目前的值。 */
  type = ({ currentTarget: input }: Typed, fit = (typed: number) => nearest(this.#setting(), typed)) => {
    const typed = input.valueAsNumber
    const next = Number.isNaN(typed) ? this.value : fit(typed)
    input.value = next === undefined ? '' : String(next)
    if (next !== undefined && next !== this.value) this.#save(next)
  }

  /** 指著時可以用滾輪調整，放在滑桿與數字框上。 */
  wheel: Attachment<HTMLInputElement> = (input) => {
    // 要能阻止畫面捲動，所以監聽時不能是 passive
    const listening = new AbortController()
    const { signal } = listening
    input.addEventListener('wheel', (event) => this.#turn(input, event), { signal, passive: false })
    // 移到別的欄位前先存，兩個欄位的預覽才不會互相蓋掉
    input.addEventListener('pointerleave', this.#settle, { signal })
    return () => {
      listening.abort()
      this.#settle()
    }
  }

  #turn(input: HTMLInputElement, event: WheelEvent) {
    // 瀏覽器已經開始捲動，這次的事件取消不了；捲動中經過的欄位不能跟著改
    if (!event.cancelable) return
    event.preventDefault()
    const notches = -notchesOf(event)
    if (notches === 0 || input.matches(':disabled')) return
    this.#rest = (this.#rest * notches < 0 ? 0 : this.#rest) + notches
    const whole = Math.trunc(this.#rest + Math.sign(notches) * 1e-6)
    this.#rest -= whole
    if (whole === 0) return
    const setting = this.#setting()
    const { min, max, step = 1 } = setting
    const jump = event.shiftKey || !this.hasSlider ? step : Math.max(step, Math.round((max - min) / NOTCHES / step) * step)
    const from = this.value ?? setting.start?.() ?? min
    const next = nearest(setting, from + whole * jump)
    // 已經到頂或到底
    if (whole > 0 ? next <= from : next >= from) return
    clearTimeout(this.#timer)
    this.#timer = window.setTimeout(this.#settle, REST_MS)
    this.#preview(next)
  }

  #preview(value: number) {
    this.#draft = value
    this.#setting().onpreview?.(value)
  }

  /** 存下滾動的結果；沒有在滾動時不做事。 */
  #settle = () => {
    if (this.#timer !== undefined) this.#save(this.#draft!)
  }

  #save(value: number) {
    clearTimeout(this.#timer)
    this.#timer = undefined
    this.#rest = 0
    this.#draft = value
    this.#setting().onchange(value)
  }
}
