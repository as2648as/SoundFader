/** 模擬電平：輸入電平加上推桿音量；總輸出是各來源的功率相加。 */
import type { Fader, Snapshot } from '../api.ts'
import { SOURCES, type SourceId } from './data.ts'

interface Input {
  level: number
  target: number
  /** 單數與雙數聲道的差距。 */
  spread: number
}

const toPower = (db: number) => 10 ** (db / 10)
const toLevel = (power: number) => (power > 0 ? 10 * Math.log10(power) : -Infinity)
const dbOf = (fader: Fader) => (typeof fader.db === 'number' ? fader.db : -Infinity)

/** 後面的聲道小聲一點，才看得出是分開的。 */
const levelAt = ({ level, spread }: Input, channel: number) =>
  level + (channel % 2 === 0 ? spread : -spread) / 2 - Math.floor(channel / 2) * 3

export class FakeLevels {
  #inputs = new Map<SourceId, Input>(
    (Object.keys(SOURCES) as SourceId[]).map((id) => [id, { level: -50, target: -50, spread: 0 }]),
  )

  /** 依時間推進輸入電平。 */
  step() {
    for (const [id, input] of this.#inputs) {
      const { low, high, channels } = SOURCES[id]
      if (Math.random() < 0.16) {
        input.target = Math.random() < 0.2 ? low : low + (high - low) * (0.55 + Math.random() * 0.45)
      }
      input.level += (input.target - input.level) * 0.4
      if (channels > 1) input.spread = Math.max(-5, Math.min(5, input.spread + (Math.random() - 0.5) * 1.6))
    }
  }

  /** 每支推桿各聲道的 dB。`boost` 用來模擬過載。 */
  read(snapshot: Snapshot, boost: number): Map<string, number[]> {
    const result = new Map<string, number[]>()
    for (const group of Object.values(snapshot.groups)) {
      const master = snapshot.faders[group.id]
      const sum = Array.from({ length: master.channels }, () => 0)
      const running = snapshot.plugins[group.plugin].state === 'connected'
      for (const id of group.faders) {
        const fader = snapshot.faders[id]
        if (!fader || fader.master) continue
        const route = fader.routes[0]
        const input = this.#inputs.get(route?.source as SourceId)
        if (!input) continue
        const audible = running && !fader.silent && fader.availability === 'active'
        const power = Array.from({ length: fader.channels }, (_, channel) =>
          audible ? toPower(levelAt(input, channel) + dbOf(fader) + boost) : 0,
        )
        for (const [index, value] of power.entries()) {
          const to = group.channels.findIndex((channel) => channel.id === route.channels[index]?.to)
          sum[to < 0 ? index : to] += value
        }
        result.set(id, power.map(toLevel))
      }
      const gain = master.mute ? -Infinity : dbOf(master)
      result.set(group.id, sum.map((power) => toLevel(power) + gain))
    }
    for (const [id, input] of this.#inputs) {
      result.set(id, Array.from({ length: SOURCES[id].channels }, (_, channel) => levelAt(input, channel)))
    }
    return result
  }
}
