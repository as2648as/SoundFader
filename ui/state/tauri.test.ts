import { beforeEach, expect, test, vi } from 'vitest'
import { TauriConnection } from './tauri.ts'

/** 假的 Tauri：記下送給核心的內容，並可以延後完成。 */
const tauri = vi.hoisted(() => ({
  receive: (_message: unknown) => {},
  batches: [] as { id: number; method: string }[][],
  finish: [] as (() => void)[],
}))

vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {
    set onmessage(receive: (message: unknown) => void) {
      tauri.receive = receive
    }
  },
  invoke: async (command: string, args: { requests: { id: number; method: string }[] }) => {
    if (command !== 'send') return
    tauri.batches.push(args.requests)
    await new Promise<void>((resolve) => tauri.finish.push(resolve))
  },
}))

const settle = () => new Promise((resolve) => setTimeout(resolve))
const mute = (id: string) => ({ id, mute: true })

beforeEach(() => {
  tauri.batches = []
  tauri.finish = []
})

test('前一批還沒送達_後面的操作等它完成才一起送出', async () => {
  const connection = new TauriConnection()
  for (const id of ['a', 'b']) void connection.request('fader.mute', mute(id))
  await settle()
  expect(tauri.batches.map((batch) => batch.length)).toEqual([1])
  void connection.request('fader.mute', mute('c'))
  tauri.finish[0]()
  await settle()
  expect(tauri.batches.map((batch) => batch.map(({ id }) => id))).toEqual([[1], [2, 3]])
})

test('結束前_等送出中與排隊的操作都送達', async () => {
  const connection = new TauriConnection()
  let isFlushed = false
  void connection.request('fader.mute', mute('a'))
  await settle()
  void connection.request('fader.mute', mute('b'))
  void connection.flush().then(() => (isFlushed = true))
  tauri.finish[0]()
  await settle()
  expect([tauri.batches.length, isFlushed]).toEqual([2, false])
  tauri.finish[1]()
  await settle()
  expect(isFlushed).toBe(true)
})

test('回覆的順序和送出不同_各自得到自己的結果', async () => {
  const connection = new TauriConnection()
  const first = connection.request('fader.set', { id: 'f1', db: -3 })
  const second = connection.request('fader.set', { id: 'f2', db: -6 })
  tauri.receive({ id: 2, result: { db: -6 } })
  tauri.receive({ id: 1, error: { code: 'offline', message: 'f1' } })
  await expect(second).resolves.toEqual({ db: -6 })
  await expect(first).rejects.toMatchObject({ code: 'offline' })
})

test('收到通知與二進位的音量_交給對應的處理', () => {
  const connection = new TauriConnection()
  const handlers = { changed: vi.fn(), meterTable: vi.fn(), meters: vi.fn(), shortcut: vi.fn() }
  connection.listen(handlers)
  const frame = new ArrayBuffer(8)
  tauri.receive({ method: 'state.changed', params: { rev: 2, state: {} } })
  tauri.receive({ method: 'meters.table', params: { version: 1, columns: [] } })
  tauri.receive({ method: 'shortcut.run', params: { id: 'settings', opens: true } })
  tauri.receive(frame)
  expect(handlers.changed).toHaveBeenCalledWith({ rev: 2, state: {} })
  expect(handlers.meterTable).toHaveBeenCalledWith({ version: 1, columns: [] })
  expect(handlers.shortcut).toHaveBeenCalledWith({ id: 'settings', opens: true })
  expect(handlers.meters).toHaveBeenCalledWith(frame)
})
