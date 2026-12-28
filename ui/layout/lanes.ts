import type { Route } from '../state/api.ts'
import { defaultPairs } from './routes.ts'

const STEREO = 2

/**
 * 各聲道分開時要畫哪些聲道。
 * 單聲道也畫左右兩條；多聲道的輸出只畫 `wired` 裡的，都沒有接線時畫前兩個。
 */
export function lanes(count: number, wired?: ReadonlySet<number>): number[] {
  const channels = Array.from({ length: Math.max(STEREO, count) }, (_, index) => index)
  if (count <= STEREO || !wired) return channels
  const shown = channels.filter((channel) => wired.has(channel))
  return shown.length > 0 ? shown : channels.slice(0, STEREO)
}

/** 輸出的哪些聲道有推桿的路由接上。 */
export function wiredChannels(
  outputs: readonly string[],
  routes: readonly Route[],
  sourceChannels: (source: string) => readonly string[],
): Set<number> {
  const pairs = routes.flatMap(({ source, channels }) =>
    channels.length > 0 ? channels : (defaultPairs(sourceChannels(source), outputs, []) ?? []),
  )
  return new Set(pairs.map(({ to }) => outputs.indexOf(to)))
}
