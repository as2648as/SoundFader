/** 模擬電平：輸入電平加上推桿音量；總輸出是各來源的功率相加。 */
import type { Fader, Snapshot } from '../api.ts'
import { SOURCES, type SourceId } from './data.ts'

interface Input {
  level: number
  target: number
  /** 左右聲道的差距。 */
  spread: number
}

const toPower = (db: number) => 10 ** (db / 10)
const toLevel = (power: number) => (power > 0 ? 10 * Math.log10(power) : -Infinity)
const dbOf = (fader: Fader) => (typeof fader.db === 'number' ? fader.db : -Infinity)

export class FakeLevels {
  #inputs = new Map<SourceId, Input>(
    (Object.keys(SOURCES) as SourceId[]).map((id) => [id, { level: -50, target: -50, spread: 0 }]),
  )

  /** 依時間推進輸入電平。 */
  step() {
    for (const [id, input] of this.#inputs) {
      const { low, high, stereo } = SOURCES[id]
      if (Math.random() < 0.16) {
        input.target = Math.random() < 0.2 ? low : low + (high - low) * (0.55 + Math.random() * 0.45)
      }
      input.level += (input.target - input.level) * 0.4
      if (stereo) input.spread = Math.max(-5, Math.min(5, input.spread + (Math.random() - 0.5) * 1.6))
    }
  }

  /** 每支推桿左右聲道的 dB。`boost` 用來模擬過載。 */
  read(snapshot: Snapshot, boost: number): Map<string, [number, number]> {
    const result = new Map<string, [number, number]>()
    for (const group of Object.values(snapshot.groups)) {
      const sum = [0, 0]
      const running = snapshot.plugins[group.plugin].state === 'connected'
      for (const id of group.faders) {
        const fader = snapshot.faders[id]
        if (!fader || fader.master) continue
        const input = this.#inputs.get(fader.routes[0]?.source as SourceId)
        if (!input) continue
        const audible = running && !fader.silent && fader.availability === 'active'
        const power = [1, -1].map((side) =>
          audible ? toPower(input.level + (side * input.spread) / 2 + dbOf(fader) + boost) : 0,
        )
        sum[0] += power[0]
        sum[1] += power[1]
        result.set(id, [toLevel(power[0]), toLevel(power[1])])
      }
      const master = snapshot.faders[group.id]
      const gain = master.mute ? -Infinity : dbOf(master)
      result.set(group.id, [toLevel(sum[0]) + gain, toLevel(sum[1]) + gain])
    }
    for (const [id, { level, spread }] of this.#inputs) result.set(id, [level + spread / 2, level - spread / 2])
    return result
  }
}
