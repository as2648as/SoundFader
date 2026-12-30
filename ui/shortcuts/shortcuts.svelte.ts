/** 視窗內的快捷鍵：找出按下的那一組要做什麼，並在該放開時放開按住的按鈕。 */
import { untrack } from 'svelte'
import type { PadPressed } from '../state/api.ts'
import type { PadView } from '../state/view.ts'
import { FEATURES, type FeatureEntry, type FeatureHost, type Stage } from './features.ts'
import { isHeld, keysOf, takesKey } from './keys.ts'
import { recording } from './recording.svelte.ts'

export interface ShortcutHost extends FeatureHost {
  stage: () => Stage
  /** 選單開著的自訂按鈕，再按一次會關閉。 */
  menuPad: () => string | null
  /** 按下按鈕；需要從選單選時一併開啟選單。 */
  pressPad: (id: string) => Promise<PadPressed['status']>
  /** 畫面上看得到這顆按鈕。 */
  showsPad: (id: string) => boolean
}

/** 還沒連到核心、不知道有哪些功能時，仍要能重新載入。 */
const RELOAD = [{ id: 'reload', keys: 'Ctrl+KeyR' }]

export class Shortcuts {
  readonly #host: ShortcutHost
  /** 用快捷鍵按住的按鈕，以及是哪一組按鍵。 */
  readonly #held = new Map<string, string>()

  constructor(host: ShortcutHost) {
    this.#host = host
  }

  /** 在其他元件之前處理，使用者指定的優先；沒有作用時交給它們。 */
  onkeydown(event: KeyboardEvent) {
    this.#releaseUnless(event)
    const keys = keysOf(event)
    const run = keys && this.#find(keys, event.target)
    if (!run) return
    event.preventDefault()
    event.stopPropagation()
    if (!event.repeat || run.repeats) run.start()
  }

  onkeyup(event: KeyboardEvent) {
    this.#releaseUnless(event)
  }

  #releaseUnless(event: KeyboardEvent) {
    for (const [id, keys] of this.#held) if (!isHeld(keys, event)) this.#release(id)
  }

  #find(keys: string, target: EventTarget | null): { start: () => void; repeats?: true } | null {
    const { panel, stage: stageOf, menuPad } = this.#host
    const stage = stageOf()
    const features = panel.ready ? panel.snapshot.features : RELOAD
    const found = features.find((one) => one.keys === keys)
    const entry = found && FEATURES[found.id]
    if (entry) {
      if (!this.#isReady(entry, keys, target)) return null
      return { start: () => entry.run(this.#host), repeats: entry.repeats }
    }
    const pad = panel.ready ? panel.pads.find((one) => one.keys === keys) : undefined
    if (!pad?.operable || takesKey(target, keys) || (stage !== 'main' && menuPad() !== pad.id)) return null
    return { start: () => void this.#press(pad, keys) }
  }

  #isReady(entry: FeatureEntry, keys: string, target: EventTarget | null) {
    const stage = this.#host.stage()
    const isOpen = stage === 'main' || (stage === 'settings' && entry.scope === 'settings')
    return (entry.scope === 'always' || (isOpen && !takesKey(target, keys))) && entry.when?.(this.#host) !== false
  }

  /** 在其他程式中也有效的功能，由主程式收到按鍵後通知。`opens` 是剛剛才叫出視窗。 */
  run = (id: string, opens: boolean) => {
    const entry = FEATURES[id]
    const { panel, stage } = this.#host
    const keys = panel.ready && panel.snapshot.features.find((one) => one.id === id)?.keys
    // 只是把看不到的畫面叫出來，不能反而關掉它
    if (!entry || !keys || (opens && entry.isShown?.(this.#host, stage()))) return
    // 正在使用其他程式時，畫面裡的焦點沒有意義
    const target = document.hasFocus() && !opens ? document.activeElement : null
    if (!recording.active && this.#isReady(entry, keys, target)) entry.run(this.#host)
  }

  /** 和用滑鼠按下相同：只送出按下與放開，怎麼執行由核心決定。 */
  async #press(pad: PadView, keys: string) {
    const { panel, pressPad, showsPad } = this.#host
    this.#held.set(pad.id, keys)
    const status = await pressPad(pad.id)
    // 看不到按鈕時，也看不到它上面的「再按一次確認」
    panel.waitingAgain = status === 'confirm' && !showsPad(pad.id) ? pad.text : null
  }

  #release(id: string) {
    this.#held.delete(id)
    this.#host.panel.releasePad(id)
  }

  /** 失去焦點、看不到視窗或離開時，之後收不到按鍵放開。 */
  releaseAll = () => {
    for (const id of [...this.#held.keys()]) this.#release(id)
  }

  /** 在 `$effect` 裡呼叫：按鈕、快捷鍵或畫面改變後，不能再按著的就放開。 */
  check() {
    const { panel, stage } = this.#host
    const isMain = stage() === 'main'
    const pads = panel.ready ? panel.pads : []
    untrack(() => {
      for (const [id, keys] of [...this.#held]) {
        const pad = pads.find((one) => one.id === id)
        if (!isMain || !pad?.operable || pad.keys !== keys) this.#release(id)
      }
    })
  }
}
