import { expect, test } from 'vitest'
import { FaderWheel } from './fader-wheel.ts'

/** 依序滾動，每次是 [經過的毫秒, 增減的 dB]，回傳每次之後的音量。 */
function scroll(start: number, steps: [wait: number, change: number][]) {
  const wheel = new FaderWheel()
  let [level, now] = [start, 1000]
  return steps.map(([wait, change]) => {
    now += wait
    level = wheel.next(level, change, now)
    return level
  })
}

test('連續往上滾_到 0 dB 停住，持續滾動也不會超過', () => {
  expect(scroll(-1.5, [[0, 1], [40, 1], [40, 1], [290, 1]])).toEqual([-0.5, 0, 0, 0])
})

test('停在 0 dB 後休息 300 ms_再滾就能超過', () => {
  expect(scroll(-1, [[0, 1], [300, 1], [40, 1]])).toEqual([0, 1, 2])
})

test('一開始就在 0 dB_第一次往上就超過', () => {
  expect(scroll(0, [[0, 1]])).toEqual([1])
})

test('往下滾_經過 0 dB 不停', () => {
  expect(scroll(1.5, [[0, -1], [40, -1], [40, -1]])).toEqual([0.5, -0.5, -1.5])
})

test('往下滾到 0 dB 後立刻往上_不必等待', () => {
  expect(scroll(1, [[0, -1], [40, 1]])).toEqual([0, 1])
})
