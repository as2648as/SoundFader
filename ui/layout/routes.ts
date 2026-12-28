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

/** 依序一對一接上兩邊都有的聲道；不超過兩個時和預設的接法相同，回傳 null。 */
export function directPairs(from: readonly string[], to: readonly string[]): Pair[] | null {
  const count = Math.min(from.length, to.length)
  return count > STEREO ? from.slice(0, count).map((source, index) => ({ from: source, to: to[index] })) : null
}

export const samePairs = (a: readonly Pair[], b: readonly Pair[]) =>
  a.length === b.length && a.every((pair) => overlap([pair], b))

/**
 * 推桿名稱後面的聲道，例如 `3+4` 與 `1–8`；只用第 1、2 聲道時是 null。
 * 核心在 `crates/sf-api/src/view.rs` 的 `channel_suffix` 用同樣的規則。
 */
export function channelSuffix(from: readonly string[], pairs: readonly Pair[]): string | null {
  const numbers = from.flatMap((id, index) => (pairs.some((pair) => pair.from === id) ? [index + 1] : []))
  if (numbers.every((number) => number <= STEREO)) return null
  const runs: number[][] = []
  for (const number of numbers) {
    const run = runs.at(-1)
    if (run?.at(-1) === number - 1) run.push(number)
    else runs.push([number])
  }
  return runs.map((run) => (run.length > 2 ? `${run[0]}–${run.at(-1)}` : run.join('+'))).join('+')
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
