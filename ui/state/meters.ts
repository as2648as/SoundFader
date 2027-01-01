import { flushSync, untrack } from 'svelte'
import { DEFAULT_MAX_DB, Scale } from '../layout/fader.ts'
import type { MeterTable } from './api.ts'

const SILENCE = -60
/** 每次更新最多下降的 dB，讓音量表平順落下。 */
const FALL = 1.6
const PEAK_HOLD_MS = 1400
/** 變化小於這個比例看不出來，不更新畫面。 */
const VISIBLE_CHANGE = 0.002

/** 取樣峰值大於 0 dBFS (數位滿刻度) 才是過載；剛好 0 只代表用滿了，見 docs/plugin-protocol.md「值」。 */
const FULL_SCALE_DB = 0

interface Level {
  shown: number
  peak: number
  peakAt: number
}

export interface MeterTarget {
  id: string
  /** 從 0 開始；沒有指定時顯示各聲道中最大的。 */
  channel?: number
  /** `fader` 和推桿共用同一把尺；`linear` 是獨立的線性刻度。 */
  scale: 'fader' | 'linear'
}

type Painter = (now: number) => void

/** 訊框開頭的版本佔 4 bytes，之後每個聲道一個 f32。 */
const HEADER_BYTES = 4

const key = (id: string, channel?: number) => (channel === undefined ? id : `${id}:${channel}`)

const linear = (db: number) => Math.min(1, Math.max(0, (db - SILENCE) / -SILENCE))

/** 對照表中的一支推桿：合併的電平，以及各聲道在訊框裡的位置與電平。 */
interface Source {
  combined: Level
  channels: { index: number; level: Level }[]
}

function update(level: Level, db: number, now: number) {
  level.shown = Math.max(SILENCE, db, level.shown - FALL)
  if (level.shown >= level.peak || now - level.peakAt > PEAK_HOLD_MS) {
    level.peak = level.shown
    level.peakAt = now
  }
}

/** 差距小到看不出來；完全沒有聲音與最大一定要準確。 */
const looksSame = (level: number, shown: number) =>
  Math.abs(level - shown) <= VISIBLE_CHANGE && (level === shown || (level !== 0 && level !== 1))

/** 即時電平直接改元素的 transform，不經過 Svelte 狀態，避免每秒 30 次重新計算畫面。 */
export class MeterBoard {
  #levels = new Map<string, Level>()
  #sources: Source[] = []
  #painters = new Set<Painter>()
  #version = -1
  #now = 0
  #scale = new Scale(DEFAULT_MAX_DB)
  #isWaiting = false

  /** 推桿的刻度改變了。 */
  setScale(scale: Scale) {
    if (scale === this.#scale) return
    this.#scale = scale
    this.#paint()
  }

  /** 換成新的對照表；仍在表內的音量表沿用目前的高度，其他的歸零。 */
  setTable({ version, columns }: MeterTable) {
    const previous = this.#levels
    this.#levels = new Map()
    const level = (id: string) => {
      const kept = previous.get(id) ?? { shown: SILENCE, peak: SILENCE, peakAt: this.#now }
      this.#levels.set(id, kept)
      return kept
    }
    const byId = new Map<string, number[]>()
    columns.forEach(({ id, channel }, index) => {
      const indexes = byId.get(id) ?? []
      indexes[channel] = index
      byId.set(id, indexes)
    })
    this.#sources = [...byId].map(([id, indexes]) => {
      // 單聲道的左右兩條相同
      const shown = indexes.length === 1 ? [indexes[0], indexes[0]] : indexes
      return {
        combined: level(key(id)),
        channels: shown.map((index, channel) => ({ index, level: level(key(id, channel)) })),
      }
    })
    this.#version = version
    this.#paint()
  }

  receive(frame: ArrayBuffer, now: number) {
    const view = new DataView(frame)
    // 對照表剛換過時，會先收到用舊表編號的資料
    if (view.getUint32(0, true) !== this.#version) return
    const read = (index: number) => view.getFloat32(HEADER_BYTES + index * 4, true)
    for (const { combined, channels } of this.#sources) {
      let loudest = -Infinity
      for (const { index, level } of channels) {
        const db = read(index)
        loudest = Math.max(loudest, db)
        update(level, db, now)
      }
      update(combined, loudest, now)
    }
    this.#now = now
    this.#paint()
  }

  /**
   * 等這個工作裡的狀態都更新到畫面上才更新音量表。核心的訊息累積時會連續處理，
   * 這時已經不存在的推桿還在畫面上，讀它的內容會出錯。同一個工作收到好幾筆也只更新一次。
   */
  #paint() {
    if (this.#isWaiting) return
    this.#isWaiting = true
    queueMicrotask(() => {
      this.#isWaiting = false
      flushSync()
      for (const paint of this.#painters) paint(this.#now)
    })
  }

  /** 正在更新的音量表與效果有幾個；換畫面後要回到原本的數量。 */
  get watching(): number {
    return this.#painters.size
  }

  isOverloaded(id: string): boolean {
    return (this.#levels.get(id)?.peak ?? SILENCE) > FULL_SCALE_DB
  }

  #register(paint: Painter): () => void {
    this.#painters.add(paint)
    // 畫面更新時才讀的資料不算依賴，否則每次改音量都會重新登記
    untrack(() => paint(this.#now))
    return () => this.#painters.delete(paint)
  }

  #level = ({ id, channel, scale }: MeterTarget, part: 'shown' | 'peak') => {
    const db = this.#levels.get(key(id, channel))?.[part] ?? SILENCE
    return scale === 'fader' ? this.#scale.positionOf(db) : linear(db)
  }

  /** 音量表的遮罩，蓋住沒有聲音的部分。方向可能中途改變，所以每次都要看。 */
  cover(target: MeterTarget, isHorizontal: () => boolean, cover: HTMLElement): () => void {
    let shown = -1
    let axis = ''
    return this.#register(() => {
      const level = this.#level(target, 'shown')
      const next = isHorizontal() ? 'X' : 'Y'
      if (looksSame(level, shown) && next === axis) return
      if (next !== axis) cover.style.transformOrigin = next === 'X' ? 'right' : 'top'
      shown = level
      axis = next
      cover.style.transform = `scale${axis}(${1 - level})`
    })
  }

  /** 峰值線，移到最高點。 */
  peak(target: MeterTarget, isHorizontal: () => boolean, peak: HTMLElement): () => void {
    let shown = -1
    let axis = ''
    return this.#register(() => {
      const level = this.#level(target, 'peak')
      const next = isHorizontal() ? 'X' : 'Y'
      if (level === shown && next === axis) return
      shown = level
      axis = next
      const empty = (1 - level) * 100
      peak.style.transform = `translate${axis}(${axis === 'X' ? -empty : empty}%)`
    })
  }

  /** 看得出改變時呼叫，`level` 是 0 到 1；一開始會先呼叫一次。 */
  watch(target: MeterTarget, change: (level: number) => void): () => void {
    let shown = -1
    return this.#register(() => {
      const level = this.#level(target, 'shown')
      if (looksSame(level, shown)) return
      shown = level
      change(level)
    })
  }

  /** 持續變化的效果。CSS 無限動畫會讓 CPU 從約 1% 升到 4%，所以和音量表一起更新。 */
  animate(change: (time: number) => void): () => void {
    return this.#register(change)
  }

  /** 任一個過載的狀態改變時呼叫。 */
  watchOverload(ids: () => readonly string[], change: (overloaded: boolean) => void): () => void {
    let shown = false
    return this.#register(() => {
      const overloaded = ids().some((id) => this.isOverloaded(id))
      if (overloaded === shown) return
      shown = overloaded
      change(overloaded)
    })
  }

  /** 過載的推桿改變時呼叫，傳入目前過載的。 */
  watchOverloaded(ids: () => readonly string[], change: (overloaded: ReadonlySet<string>) => void): () => void {
    let shown: ReadonlySet<string> = new Set()
    return this.#register(() => {
      const overloaded = ids().filter((id) => this.isOverloaded(id))
      if (overloaded.length === shown.size && overloaded.every((id) => shown.has(id))) return
      shown = new Set(overloaded)
      change(shown)
    })
  }

  /** 任一個過載時，在元素加上 data-overload。 */
  overload(ids: () => readonly string[], element: HTMLElement): () => void {
    const stop = this.watchOverload(ids, (overloaded) => element.toggleAttribute('data-overload', overloaded))
    return () => {
      stop()
      element.toggleAttribute('data-overload', false)
    }
  }
}
