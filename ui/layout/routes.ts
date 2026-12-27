import type { Route } from '../state/api.ts'

/** 來源的一個聲道接到群組的一個聲道。 */
export interface Pair {
  from: string
  to: string
}

/** 一支推桿最多用兩個聲道，通常是左右。 */
const STEREO = 2

const same = (a: Pair, b: Pair) => a.from === b.from && a.to === b.to

export const overlap = (a: readonly Pair[], b: readonly Pair[]) => a.some((pair) => b.some((other) => same(pair, other)))

/** 每一種接法都列出來，用來選擇聲道。 */
export const allPairs = (from: readonly string[], to: readonly string[]): Pair[] =>
  from.flatMap((source) => to.map((target) => ({ from: source, to: target })))

/**
 * 預設的接法：單聲道接到左右兩邊，其他的左對左、右對右。
 * 來源有很多聲道時，從還沒有推桿的那一對開始；全部都有推桿時回傳 null。
 */
export function defaultPairs(from: readonly string[], to: readonly string[], used: readonly Pair[]): Pair[] | null {
  const targets = to.slice(0, STEREO)
  if (from.length === 0 || targets.length === 0) return null
  if (from.length === 1) {
    const pairs = allPairs(from, targets)
    return overlap(pairs, used) ? null : pairs
  }
  for (let start = 0; start < from.length; start += STEREO) {
    const pairs = from
      .slice(start, start + STEREO)
      .map((source, index) => ({ from: source, to: targets[index] ?? targets[0] }))
    if (!overlap(pairs, used)) return pairs
  }
  return null
}

/** 原本的接法有沒有任何一條不在新的裡面。 */
export const dropsRoutes = (before: readonly Route[], after: readonly Route[]) =>
  before.some(({ source, channels }) => {
    const kept = after.filter((route) => route.source === source).flatMap((route) => route.channels)
    return channels.some((pair) => !overlap([pair], kept))
  })

/** 勾選或取消一種接法，順序和 `all` 相同。 */
export function togglePair(pairs: readonly Pair[], pair: Pair, all: readonly Pair[]): Pair[] {
  const next = pairs.some((other) => same(other, pair)) ? pairs.filter((other) => !same(other, pair)) : [...pairs, pair]
  return all.filter((candidate) => next.some((other) => same(other, candidate)))
}
