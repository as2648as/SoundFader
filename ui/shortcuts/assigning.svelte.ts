/** 指定一個項目的快捷鍵：等使用者按下新的組合、說明不能用的原因，以及按鍵已經有別的用途時怎麼辦。 */
import { isMessageKey, t } from '../i18n/index.svelte.ts'
import { ApiError, type Params } from '../state/api.ts'
import { featureItems, padItems, type ShortcutItem, type ShortcutSource } from './items.ts'
import { keysLabel } from './keyboard.svelte.ts'
import { heldOf, keysOf } from './keys.ts'
import { recording } from './recording.svelte.ts'

export class Assigning {
  readonly #host: ShortcutSource
  readonly #item: () => ShortcutItem
  isRecording = $state(false)
  /** 已經按著的組合鍵。 */
  held = $state('')
  #problem = $state<string | null>(null)
  /** 按鍵已經有別的用途，等使用者決定。 */
  #conflict = $state.raw<{ keys: string; user: string } | null>(null)

  constructor(host: ShortcutSource, item: () => ShortcutItem) {
    this.#host = host
    this.#item = item
  }

  /** 目前使用這組按鍵的項目。 */
  readonly #user = $derived.by(() => {
    const id = this.#conflict?.user
    return id === undefined ? undefined : [...featureItems(this.#host), ...padItems(this.#host)].find((one) => one.id === id)
  })

  /** 按鍵的文字；等待時是已經按著的組合鍵。 */
  readonly text = $derived.by(() => {
    if (this.isRecording) return this.held ? `${this.held}+…` : t('shortcutPress')
    const { keys } = this.#item()
    return keys === null ? t('shortcutNone') : keysLabel(keys)
  })

  /** 等待時怎麼做，或上一次為什麼沒有改成。 */
  readonly note = $derived.by<{ text: string; bad: boolean } | null>(() => {
    if (this.isRecording) return { text: t('shortcutPressHint'), bad: false }
    if (this.#problem) return { text: this.#problem, bad: true }
    if (!this.#conflict || !this.#user) return null
    const names = { keys: keysLabel(this.#conflict.keys), name: this.#user.name }
    return { text: t(this.#user.fixed ? 'shortcutConflictFixed' : 'shortcutConflict', names), bad: true }
  })

  /** 可以選擇換過來。 */
  readonly canReplace = $derived.by(() => this.#user !== undefined && !this.#user.fixed)

  /** 現在可以在其他程式中使用；不行的不顯示開關。 */
  readonly canBeGlobal = $derived.by(() => {
    const { keys, blocked } = this.#item()
    return keys !== null && blocked === null
  })

  /** 打開了但沒有生效的原因。 */
  readonly globalNote = $derived.by(() => {
    const { problem } = this.#item()
    return problem ? `${t('shortcutInactive')}${t(`shortcutProblem.${problem}`)}` : undefined
  })

  #record(on: boolean) {
    this.isRecording = recording.active = on
    // 已經在其他程式中有效的按鍵會先被攔下，等待時要停用才收得到
    this.#host.request('shortcut.record', { on }).catch((error: unknown) => console.warn('無法暫停快捷鍵', error))
  }

  start = () => {
    this.dismiss()
    this.held = ''
    this.#record(true)
  }

  stop = () => {
    if (this.isRecording) this.#record(false)
  }

  /** 收起說明，按鍵不變。 */
  dismiss = () => {
    this.#problem = null
    this.#conflict = null
  }

  onkeydown = (event: KeyboardEvent) => {
    if (!this.isRecording) return
    const keys = keysOf(event)
    // 照常移到下一個控制項，並結束等待
    if (keys === 'Tab' || keys === 'Shift+Tab') return
    event.preventDefault()
    event.stopPropagation()
    if (event.repeat) return
    this.held = heldOf(event)
    if (keys === null) return
    this.stop()
    if (keys !== 'Escape') void this.assign(keys)
  }

  onkeyup = (event: KeyboardEvent) => {
    if (!this.isRecording) return
    event.preventDefault()
    this.held = heldOf(event)
  }

  async #change(change: Omit<Params<'shortcut.set'>, 'id'>) {
    this.dismiss()
    try {
      await this.#host.request('shortcut.set', { id: this.#item().id, ...change })
    } catch (error) {
      if (!(error instanceof ApiError)) throw error
      const { code, target = 'unknown' } = error
      const reason = `shortcutProblem.${target}`
      if (code === 'conflict' && change.keys) this.#conflict = { keys: change.keys, user: target }
      else this.#problem = t(code !== 'invalidParams' ? 'editFailed' : isMessageKey(reason) ? reason : 'shortcutProblem.unknown')
    }
  }

  assign = (keys: string | null) => this.#change({ keys })

  replace = () => (this.#conflict ? this.#change({ keys: this.#conflict.keys, replace: true }) : Promise.resolve())

  setGlobal = (global: boolean) => this.#change({ global })
}
