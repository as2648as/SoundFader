import { untrack } from 'svelte'
import { positionOf } from '../layout/fader.ts'
import type { MeterTable } from './api.ts'

const SILENCE = -60
/** 每次更新最多下降的 dB，讓音量表平順落下。 */
const FALL = 1.6
const PEAK_HOLD_MS = 1400
/** 變化小於這個比例看不出來，不更新畫面。 */
const VISIBLE_CHANGE = 0.002
const BREATHE_MS = 1800

/** 0 dB 以上視為過載，見 docs/plugin-protocol.md。 */
const OVERLOAD_DB = 0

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

function scaled(db: number, scale: MeterTarget['scale']): number {
  if (scale === 'fader') return positionOf(db)
  return Math.min(1, Math.max(0, (db - SILENCE) / -SILENCE))
}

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

/** 即時音量直接改元素的 transform，不經過 Svelte 狀態，避免每秒 30 次重新計算畫面。 */
export class MeterBoard {
  #levels = new Map<string, Level>()
  #sources: Source[] = []
  #painters = new Set<Painter>()
  #version = -1
  #now = 0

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
    this.#paint(this.#now)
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
    this.#paint(now)
  }

  #paint(now: number) {
    this.#now = now
    for (const paint of this.#painters) paint(now)
  }

  isOverloaded(id: string): boolean {
    return (this.#levels.get(id)?.peak ?? SILENCE) >= OVERLOAD_DB
  }

  #register(paint: Painter): () => void {
    this.#painters.add(paint)
    // 畫面更新時才讀的資料不算依賴，否則每次改音量都會重新登記
    untrack(() => paint(this.#now))
    return () => this.#painters.delete(paint)
  }

  #level = ({ id, channel, scale }: MeterTarget, part: 'shown' | 'peak') =>
    scaled(this.#levels.get(key(id, channel))?.[part] ?? SILENCE, scale)

  /** 音量表的遮罩，蓋住沒有聲音的部分。方向可能中途改變，所以每次都要看。 */
  cover(target: MeterTarget, isHorizontal: () => boolean, cover: HTMLElement): () => void {
    let shown = -1
    let axis = ''
    return this.#register(() => {
      const level = this.#level(target, 'shown')
      const next = isHorizontal() ? 'X' : 'Y'
      const isSame = Math.abs(level - shown) <= VISIBLE_CHANGE && (level === shown || (level !== 0 && level !== 1))
      if (isSame && next === axis) return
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

  /** 每次更新都呼叫，`level` 是 0 到 1。 */
  watch(target: MeterTarget, change: (level: number) => void): () => void {
    return this.#register(() => change(this.#level(target, 'shown')))
  }

  /** 持續變化的效果。CSS 無限動畫會讓 CPU 從約 1% 升到 4%，所以和音量表一起更新。 */
  animate(change: (time: number) => void): () => void {
    return this.#register(change)
  }

  /** 音量表：遮罩蓋住沒有聲音的部分，峰值線移到最高點。 */
  meter(target: MeterTarget & { horizontal: boolean }, cover: HTMLElement, peak: HTMLElement | null): () => void {
    const id = key(target.id, target.channel)
    let shown = -1
    let shownPeak = -1
    return this.#register(() => {
      const meter = this.#levels.get(id)
      const level = scaled(meter?.shown ?? SILENCE, target.scale)
      if (Math.abs(level - shown) > VISIBLE_CHANGE || (level !== shown && (level === 0 || level === 1))) {
        shown = level
        cover.style.transform = target.horizontal ? `scaleX(${1 - level})` : `scaleY(${1 - level})`
      }
      if (!peak) return
      const top = scaled(meter?.peak ?? SILENCE, target.scale)
      if (top === shownPeak) return
      shownPeak = top
      peak.style.transform = `translateY(${(1 - top) * 100}%)`
    })
  }

  /** 完整特效下，推桿色條跟著聲音變亮。 */
  glow(id: string, scale: MeterTarget['scale'], element: HTMLElement): () => void {
    let shown = -1
    const stop = this.#register(() => {
      const level = Math.round(scaled(this.#levels.get(id)?.shown ?? SILENCE, scale) * 50) / 50
      if (level === shown) return
      shown = level
      element.style.opacity = String(0.5 + level * 0.4)
    })
    return () => {
      stop()
      element.style.opacity = ''
    }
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

  /** 任一個過載時，在元素加上 data-overload。 */
  overload(ids: () => readonly string[], element: HTMLElement): () => void {
    const stop = this.watchOverload(ids, (overloaded) => element.toggleAttribute('data-overload', overloaded))
    return () => {
      stop()
      element.toggleAttribute('data-overload', false)
    }
  }

  /** 靜音鈕的明暗。CSS 無限動畫會讓 CPU 從約 1% 升到 4%，所以和音量表一起更新。 */
  breathe(element: HTMLElement): () => void {
    const stop = this.#register((now) => {
      element.style.opacity = (0.7 + 0.3 * Math.cos(((now % BREATHE_MS) / BREATHE_MS) * 2 * Math.PI)).toFixed(3)
    })
    return () => {
      stop()
      element.style.opacity = ''
    }
  }
}
