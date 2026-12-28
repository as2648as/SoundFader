import { beforeEach, expect, test, vi } from 'vitest'
import type { Window } from '@tauri-apps/api/window'
import { WindowState } from './window.svelte.ts'

/** 假的主程式：記下畫面呼叫的指令，並可以送出通知。 */
const app = vi.hoisted(() => ({
  notify: (_event: unknown) => {},
  commands: [] as string[],
}))

vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {
    set onmessage(notify: (event: unknown) => void) {
      app.notify = notify
    }
  },
  invoke: async (command: string) => void app.commands.push(command),
}))

beforeEach(() => {
  app.commands = []
  vi.stubGlobal('addEventListener', () => {})
  return () => vi.unstubAllGlobals()
})

test('主程式要結束_操作都送達後才回報', async () => {
  let finish = () => {}
  const flush = () => new Promise<void>((resolve) => (finish = resolve))
  new WindowState({ isMaximized: async () => false } as Window, { moved: () => {}, wallpaper: () => {}, flush })
  app.commands = []
  app.notify({ type: 'quitting' })
  await Promise.resolve()
  expect(app.commands).toEqual([])
  finish()
  await vi.waitFor(() => expect(app.commands).toEqual(['page_flushed']))
})
