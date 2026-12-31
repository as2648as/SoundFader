/** 推桿的操作與無障礙資訊。樣式插件只把它們放到自己的元素上，所以每一種樣式的操作都相同。 */
import { untrack } from 'svelte'
import type { Attachment } from 'svelte/attachments'
import { t } from '../../i18n/index.svelte.ts'
import { FaderWheel } from '../../layout/fader-wheel.ts'
import { clampDb, formatDb, MIN_DB, parseDb, type Scale } from '../../layout/fader.ts'
import type { ChannelEvents, ChannelView } from '../../state/view.ts'
import type { Controls } from '../../style-plugins/api.ts'
import { arrowStep } from '../edit/drag.ts'
import { canSetLevel, isLocked } from './channel.ts'

export type ControlName = keyof Controls

/** 目前的狀態；每次使用時才讀取。 */
export interface ControlState {
  channel: ChannelView
  horizontal: boolean
  step: number
  fineStep: number
  events: ChannelEvents
}

interface Reports {
  hovered: (on: boolean) => void
  dragging: (on: boolean) => void
}

const PAGE_STEP = 3
/** 按住 Shift 拖曳時的速度。 */
const FINE_DRAG = 0.2
const MENU_GAP = 4
/** 滾輪一格的像素；觸控板會送出很多更小的量。 */
const NOTCH = 100

/** 加上監聽；`signal` 中止時全部移除。 */
type Listen = <K extends keyof HTMLElementEventMap>(type: K, run: (event: HTMLElementEventMap[K]) => void) => void

/** 一個元素上的操作：先裝好監聽，之後狀態改變時呼叫傳回的函式。 */
type Setup = (element: HTMLElement, on: Listen, signal: AbortSignal) => () => void

export class StyleControls {
  readonly attachments: Controls
  /** 樣式目前放上了哪些操作。 */
  readonly placed = new Map<ControlName, HTMLElement>()
  #updates = new Map<HTMLElement, () => void>()
  #state: () => ControlState
  #report: Reports

  constructor(state: () => ControlState, report: Reports) {
    this.#state = state
    this.#report = report
    this.attachments = {
      title: this.#attach('title', this.#title),
      level: this.#attach('level', this.#level),
      fader: this.#attach('fader', this.#fader),
      mute: this.#attach('mute', this.#mute),
      solo: this.#attach('solo', this.#solo),
    }
  }

  /** 狀態改變後呼叫，更新元素上的無障礙資訊。 */
  update() {
    // 樣式還沒放上操作時也要讀取，之後狀態改變才會再呼叫
    this.#state()
    for (const update of this.#updates.values()) update()
  }

  #attach(name: ControlName, setup: Setup): Attachment<HTMLElement> {
    return (element) => {
      const listening = new AbortController()
      const { signal } = listening
      const on: Listen = (type, run) => element.addEventListener(type, run, { signal, passive: false })
      this.placed.set(name, element)
      // 狀態改變時由 `update` 更新；重新裝一次會中斷正在進行的拖曳
      untrack(() => {
        const update = setup(element, on, signal)
        this.#updates.set(element, update)
        update()
      })
      return () => {
        listening.abort()
        this.#updates.delete(element)
        if (this.placed.get(name) === element) this.placed.delete(name)
      }
    }
  }

  // ---- 名稱 ----

  #title: Setup = (element, on, signal) => {
    asButton(element, on)
    element.setAttribute('data-title', '')
    const { channel, events } = this.#state()
    const { id } = channel
    const stop = events.move?.source(element, () => id)
    if (stop) signal.addEventListener('abort', stop)
    on('click', (event) => {
      const { channel, events } = this.#state()
      if (events.edit) return events.edit.select(channel.id)
      event.stopPropagation()
      const { left, bottom } = element.getBoundingClientRect()
      events.menu(channel.id, left, bottom + MENU_GAP)
    })
    // 編輯版面時，在名稱上按 Alt + 方向鍵調整順序
    on('keydown', (event) => {
      const { channel, events } = this.#state()
      const step = arrowStep(event)
      if (!events.edit || !event.altKey || !step || channel.hidden) return
      event.preventDefault()
      events.edit.nudge(channel.id, step)
    })
    return () => {
      const { channel, events } = this.#state()
      const note = channel.missing === 'removed' ? t('removed') : channel.idle ? t('notPlaying') : ''
      const hint = events.edit ? t('openFaderSettings') : events.move?.canMove(id) && t('moveToOutput')
      set(element, 'title', [channel.title, note, hint].filter(Boolean).join(' · '))
      set(element, 'aria-label', note ? `${channel.title}, ${note}` : channel.title)
      set(element, 'aria-haspopup', events.edit ? null : 'menu')
    }
  }

  // ---- 數值 ----

  #level: Setup = (element, _, signal) => {
    const input = document.createElement('input')
    Object.assign(input, { type: 'text', inputMode: 'decimal', autocomplete: 'off', maxLength: 8 })
    input.setAttribute('data-level-input', '')
    /** 使用者改過、還沒套用的內容；有值時不被讀回的音量蓋掉。 */
    let draft: string | null = null
    const on: Listen = (type, run) => input.addEventListener(type, run, { signal })
    const show = () => {
      const { db } = this.#state().channel
      const text = draft ?? (db === null ? '—' : formatDb(db))
      if (input.value !== text) input.value = text
    }
    on('input', () => (draft = input.value))
    on('focus', () => input.select())
    // 看不懂的內容不套用，直接還原成目前的音量
    on('blur', () => {
      const value = draft === null ? null : parseDb(draft)
      draft = null
      show()
      if (value !== null) this.#set(value)
    })
    on('keydown', (event) => {
      if (event.key === 'Enter' && !event.isComposing) input.blur()
      if (event.key !== 'Escape') return
      event.stopPropagation()
      draft = null
      input.blur()
    })
    // 第一次點擊要全選，瀏覽器預設的 mousedown 會把選取範圍取消
    on('mousedown', (event) => {
      if (document.activeElement === input) return
      event.preventDefault()
      input.focus()
    })

    const texts = [...element.childNodes]
    let editable: boolean | null = null
    return () => {
      const { channel } = this.#state()
      // 沒有綁定來源時沒有音量可以輸入，保留樣式原本的文字
      if (editable !== (editable = channel.missing !== 'unlinked')) element.replaceChildren(...(editable ? [input] : texts))
      set(input, 'title', [channel.levelNote, t('levelHint')].filter(Boolean).join('\n'))
      set(input, 'aria-label', `${channel.title} dB`)
      input.disabled = isLocked(channel)
      input.readOnly = !canSetLevel(channel)
      show()
    }
  }

  // ---- 推桿 ----

  /** 沒有音量時從最底開始。 */
  get #db() {
    return this.#state().channel.db ?? -Infinity
  }

  #set(db: number) {
    const { channel, events } = this.#state()
    if (canSetLevel(channel)) events.level(channel.id, clampDb(db, channel.maxDb))
  }

  #fader: Setup = (element, on, signal) => {
    /** 移除時不能再讀取狀態，而且結束的要是同一支推桿，所以開始時就記下來。刻度中途改變時也用原本的。 */
    let drag: { id: string; events: ChannelEvents; scale: Scale; last: number; position: number; travel: Travel } | null = null
    const fromWheel = new FaderWheel()
    const stepOf = ({ shiftKey }: { shiftKey: boolean }) => (shiftKey ? this.#state().fineStep : this.#state().step)
    const nudge = (db: number) => this.#set(Math.max(MIN_DB, this.#db) + db)
    const along = ({ clientX, clientY }: PointerEvent, { axis }: Travel) => (axis === 'both' ? clientX - clientY : axis === 'x' ? clientX : -clientY)
    const isDisabled = () => !canSetLevel(this.#state().channel)

    element.tabIndex = 0
    element.style.touchAction = 'none'
    set(element, 'role', 'slider')
    set(element, 'aria-valuemin', String(MIN_DB))

    on('pointerenter', () => this.#report.hovered(true))
    on('pointerleave', () => this.#report.hovered(false))
    on('pointerdown', (event) => {
      if (event.button !== 0 || isDisabled()) return
      const { channel, events, horizontal } = this.#state()
      const travel = travelOf(element, horizontal)
      const { scale } = channel
      drag = { id: channel.id, events, scale, last: along(event, travel), position: scale.positionOf(this.#db), travel }
      element.setPointerCapture(event.pointerId)
      element.focus({ preventScroll: true })
      event.preventDefault()
      this.#report.dragging(true)
      events.hold(channel.id, true)
    })
    on('pointermove', (event) => {
      if (!drag) return
      const at = along(event, drag.travel)
      const moved = ((at - drag.last) / drag.travel.length) * (event.shiftKey ? FINE_DRAG : 1)
      drag.last = at
      if (moved === 0 || isDisabled()) return
      drag.position = Math.min(1, Math.max(0, drag.position + moved))
      drag.events.level(drag.id, clampDb(drag.scale.dbAt(drag.position), this.#state().channel.maxDb))
    })
    const end = () => {
      if (!drag) return
      const { id, events } = drag
      drag = null
      this.#report.dragging(false)
      events.hold(id, false)
    }
    on('pointerup', end)
    on('pointercancel', end)
    on('lostpointercapture', end)
    signal.addEventListener('abort', end)
    on('dblclick', () => this.#set(0))
    on('keydown', (event) => {
      if (isDisabled() || event.ctrlKey || event.altKey || event.metaKey) return
      const step = stepOf(event)
      const actions: Record<string, () => void> = {
        ArrowUp: () => nudge(step),
        ArrowRight: () => nudge(step),
        ArrowDown: () => nudge(-step),
        ArrowLeft: () => nudge(-step),
        PageUp: () => nudge(PAGE_STEP),
        PageDown: () => nudge(-PAGE_STEP),
        Home: () => this.#set(MIN_DB),
        End: () => this.#set(this.#state().channel.maxDb),
        '0': () => this.#set(0),
      }
      const action = actions[event.key]
      if (!action) return
      event.preventDefault()
      action()
    })
    // 滾輪要能阻止畫面捲動，所以監聽時不能是 passive
    on('wheel', (event) => {
      // 瀏覽器已經開始捲動，這次的事件取消不了；畫面正在捲動時不能同時調整音量
      if (!event.cancelable) return
      event.preventDefault()
      const delta = event.deltaY || event.deltaX
      if (delta === 0 || isDisabled()) return
      const { channel, events } = this.#state()
      const isPixels = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL
      const notches = isPixels ? Math.min(1, Math.max(-1, delta / NOTCH)) : Math.sign(delta)
      const from = Math.max(MIN_DB, this.#db)
      const next = fromWheel.next(from, -notches * stepOf(event), event.timeStamp)
      const to = clampDb(next, channel.maxDb)
      // 還沒累積到 0.1 dB、停在 0 dB、已經到頂或到底時不變，不要重送
      if (next !== from && (delta < 0 ? to > this.#db : to < this.#db)) events.level(channel.id, to)
    })
    return () => {
      const { channel, horizontal } = this.#state()
      set(element, 'aria-label', channel.title)
      set(element, 'aria-orientation', horizontal ? 'horizontal' : 'vertical')
      set(element, 'aria-valuemax', String(channel.maxDb))
      set(element, 'aria-valuenow', String(Math.max(MIN_DB, this.#db)))
      set(element, 'aria-valuetext', `${formatDb(this.#db)} dB`)
      set(element, 'aria-disabled', String(isDisabled()))
    }
  }

  // ---- 靜音與獨奏 ----

  #mute: Setup = (element, on) =>
    this.#toggle(element, on, {
      isOn: ({ muted }) => muted === true,
      press: ({ id, muted }, { mute }) => mute(id, !muted),
      hint: () => t('mute'),
      name: () => t('mute'),
    })

  #solo: Setup = (element, on) =>
    this.#toggle(element, on, {
      isOn: ({ soloed }) => soloed,
      press: ({ id, soloed }, { solo }) => solo(id, !soloed),
      hint: () => t('soloHint'),
      name: () => t('solo'),
    })

  #toggle(
    element: HTMLElement,
    on: Listen,
    button: {
      isOn: (channel: ChannelView) => boolean
      press: (channel: ChannelView, events: ChannelEvents) => void
      hint: () => string
      name: () => string
    },
  ) {
    asButton(element, on)
    on('click', () => {
      const { channel, events } = this.#state()
      if (channel.operable) button.press(channel, events)
    })
    return () => {
      const { channel } = this.#state()
      set(element, 'title', button.hint())
      set(element, 'aria-label', `${channel.title} ${button.name()}`)
      set(element, 'aria-pressed', String(button.isOn(channel)))
      if (element instanceof HTMLButtonElement) element.disabled = !channel.enabled
      set(element, 'aria-disabled', String(!channel.operable))
    }
  }
}

/** 沒有改變就不寫，避免每次調整音量都更新整組推桿的元素。 */
function set(element: HTMLElement, name: string, value: string | null) {
  if (element.getAttribute(name) === value) return
  if (value === null) element.removeAttribute(name)
  else element.setAttribute(name, value)
}

/** 不是按鈕的元素也要能用鍵盤操作。 */
function asButton(element: HTMLElement, on: Listen) {
  if (element instanceof HTMLButtonElement) {
    element.type = 'button'
    return
  }
  element.tabIndex = 0
  set(element, 'role', 'button')
  on('keydown', (event) => {
    if (event.key !== 'Enter' && event.key !== ' ') return
    event.preventDefault()
    element.click()
  })
}

/** 拖曳多遠是整段行程，以及往哪個方向拖。 */
export interface Travel {
  length: number
  axis: 'x' | 'y' | 'both'
}

/** 自己指定行程的不是一條直的滑軌，例如旋鈕，所以往上或往右都是變大。 */
export function travelOf(element: HTMLElement, horizontal: boolean): Travel {
  const style = getComputedStyle(element)
  const own = parseFloat(style.getPropertyValue('--drag-length'))
  if (own > 0) return { length: own, axis: 'both' }
  const length = horizontal
    ? element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
    : element.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)
  return { length: Math.max(1, length), axis: horizontal ? 'x' : 'y' }
}
