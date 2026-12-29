import { expect, test } from 'vitest'
import { FaderWheel } from './fader-wheel.ts'
import { clampDb } from './fader.ts'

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

/** 照介面的用法，每次之後都取到 0.1 dB；回傳最後的音量。 */
function slide(start: number, changes: number[], wait: number, wheel = new FaderWheel()) {
  let [level, now] = [start, 1000]
  for (const change of changes) level = clampDb(wheel.next(level, change, (now += wait)))
  return level
}

test.each([
  ['從 0 dB 往上', 0, 0.04, 0.8],
  ['從 -20 dB 往下', -20, -0.04, -20.8],
])('%s滑動，每次不到 0.1 dB_累積後照總量調整', (_name, start, change, end) => {
  for (const wait of [10, 1000]) expect(slide(start, Array(20).fill(change), wait)).toBe(end)
})

test('小數相加剛好是 0.1 dB_立刻調整', () => {
  expect(slide(-20, [0.04, 0.04, 0.02], 10)).toBe(-19.9)
})

test('改變方向_丟掉還沒用到的量', () => {
  expect(slide(-20, [0.09, -0.09, 0.09], 10)).toBe(-20)
})

test('小幅度往上滑到 0 dB_停住期間不累積，休息後才超過', () => {
  const wheel = new FaderWheel()
  const raise = (level: number, now: number) => clampDb(wheel.next(level, 0.06, now))
  let level = -0.1
  for (let now = 1000; now < 3000; now += 100) level = raise(level, now)
  expect(level).toBe(0)
  expect(raise(0, 3200)).toBe(0)
  expect(raise(0, 3210)).toBe(0.1)
})

test('讀回的音量不是 0.1 dB 的倍數_往上滾仍停在 0 dB', () => {
  expect(slide(-1.02, [1, 1, 1], 40)).toBe(0)
})
