import { expect, test } from 'vitest'
import { MeterBoard } from './meters.ts'

const element = () => {
  const attributes = new Set<string>()
  return {
    style: { transform: '', opacity: '' },
    toggleAttribute: (name: string, on: boolean) => (on ? attributes.add(name) : attributes.delete(name)),
    hasAttribute: (name: string) => attributes.has(name),
  }
}
/** 依合約的二進位格式組成一筆電平。 */
function frame(version: number, values: number[]): ArrayBuffer {
  const view = new DataView(new ArrayBuffer(4 + values.length * 4))
  view.setUint32(0, version, true)
  values.forEach((value, index) => view.setFloat32(4 + index * 4, value, true))
  return view.buffer
}

function boardWith(columns: [id: string, channel: number][]): MeterBoard {
  const board = new MeterBoard()
  board.setTable({ version: 1, columns: columns.map(([id, channel]) => ({ id, channel })) })
  return board
}

type Fake = ReturnType<typeof element>
const html = (fake: Fake) => fake as unknown as HTMLElement

test('左右聲道音量不同_合併顯示較大的那邊', () => {
  const board = boardWith([['a', 0], ['a', 1]])
  const [combined, left] = [element(), element()]
  board.cover({ id: 'a', scale: 'linear' }, () => false, html(combined))
  board.cover({ id: 'a', channel: 0, scale: 'linear' }, () => false, html(left))
  board.receive(frame(1, [-30, -15]), 0)
  expect(combined.style.transform).toBe('scaleY(0.25)')
  expect(left.style.transform).toBe('scaleY(0.5)')
})

test('單聲道來源_左右兩條相同', () => {
  const board = boardWith([['a', 0]])
  const right = element()
  board.cover({ id: 'a', channel: 1, scale: 'linear' }, () => true, html(right))
  board.receive(frame(1, [-30]), 0)
  expect(right.style.transform).toBe('scaleX(0.5)')
})

test('第三聲道以後過載_合併的音量表與過載標示都看得出來', () => {
  const board = boardWith([['a', 0], ['a', 1], ['a', 2], ['a', 3]])
  const [strip, combined, third] = [element(), element(), element()]
  board.overload(() => ['a'], html(strip))
  board.cover({ id: 'a', scale: 'linear' }, () => false, html(combined))
  board.cover({ id: 'a', channel: 2, scale: 'linear' }, () => false, html(third))
  board.receive(frame(1, [-30, -30, 0.1, -30]), 0)
  expect(strip.hasAttribute('data-overload')).toBe(true)
  expect(combined.style.transform).toBe('scaleY(0)')
  expect(third.style.transform).toBe('scaleY(0)')
})

test('音量表在推桿內_和推桿共用同一把尺', () => {
  const board = boardWith([['a', 0]])
  const cover = element()
  board.cover({ id: 'a', scale: 'fader' }, () => false, html(cover))
  board.receive(frame(1, [0]), 0)
  expect(cover.style.transform).toBe('scaleY(0.25)')
})

test('聲音停止_峰值線先停留 1.4 秒才落下', () => {
  const board = boardWith([['a', 0]])
  const [cover, peak] = [element(), element()]
  board.cover({ id: 'a', scale: 'linear' }, () => false, html(cover))
  board.peak({ id: 'a', scale: 'linear' }, () => false, html(peak))
  board.receive(frame(1, [-30]), 0)
  board.receive(frame(1, [-60]), 1400)
  expect(peak.style.transform).toBe('translateY(50%)')
  board.receive(frame(1, [-60]), 1401)
  expect(peak.style.transform).not.toBe('translateY(50%)')
})

test('任一支推桿過載_標示過載並在峰值落下後取消', () => {
  const board = boardWith([['a', 0], ['b', 0]])
  const tab = element()
  board.overload(() => ['a', 'b'], html(tab))
  board.receive(frame(1, [-20, 0.1]), 0)
  expect(tab.hasAttribute('data-overload')).toBe(true)
  board.receive(frame(1, [-20, -60]), 1500)
  expect(tab.hasAttribute('data-overload')).toBe(false)
})

test('剛好 0 dBFS_不標示過載，超過才標示', () => {
  const board = boardWith([['a', 0]])
  const strip = element()
  board.overload(() => ['a'], html(strip))
  board.receive(frame(1, [0]), 0)
  expect(strip.hasAttribute('data-overload')).toBe(false)
  board.receive(frame(1, [0.1]), 33)
  expect(strip.hasAttribute('data-overload')).toBe(true)
})

test('元件移除後_不再更新該元素', () => {
  const board = boardWith([['a', 0]])
  const cover = element()
  const stop = board.cover({ id: 'a', scale: 'linear' }, () => false, html(cover))
  stop()
  board.receive(frame(1, [0]), 0)
  expect(cover.style.transform).toBe('scaleY(1)')
})

test('對照表已更換_丟掉用舊表編號的資料', () => {
  const board = boardWith([['a', 0]])
  const cover = element()
  board.cover({ id: 'b', scale: 'linear' }, () => false, html(cover))
  board.setTable({ version: 2, columns: [{ id: 'b', channel: 0 }] })
  board.receive(frame(1, [-30]), 0)
  expect(cover.style.transform).toBe('scaleY(1)')
  board.receive(frame(2, [-30]), 0)
  expect(cover.style.transform).toBe('scaleY(0.5)')
})

test('中途改變方向_遮罩改成沿著另一個方向', () => {
  const board = boardWith([['a', 0]])
  const cover = element()
  let horizontal = false
  board.cover({ id: 'a', scale: 'linear' }, () => horizontal, html(cover))
  board.receive(frame(1, [-30]), 0)
  expect(cover.style.transform).toBe('scaleY(0.5)')
  horizontal = true
  board.receive(frame(1, [-30]), 33)
  expect(cover.style.transform).toBe('scaleX(0.5)')
})
