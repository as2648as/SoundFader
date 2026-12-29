import { beforeEach, expect, test, vi } from 'vitest'
import type { Window } from '@tauri-apps/api/window'
import { WindowState } from './window.svelte.ts'

/** 假的主程式：記下畫面呼叫的指令，並可以送出通知。 */
const app = vi.hoisted(() => ({
  notify: (_event: unknown) => {},
  commands: [] as string[],
  isMaximized: false,
}))

vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {
    set onmessage(notify: (event: unknown) => void) {
      app.notify = notify
    }
  },
  invoke: async (command: string) => {
    app.commands.push(command)
    if (command === 'is_maximized') return app.isMaximized
  },
}))

beforeEach(() => {
  app.commands = []
  vi.stubGlobal('addEventListener', () => {})
  return () => vi.unstubAllGlobals()
})

test('以最大化開啟_顯示前就用還原的按鈕', async () => {
  app.isMaximized = true
  let resized = () => {}
  vi.stubGlobal('addEventListener', (_type: string, listener: () => void) => (resized = listener))
  // 視窗還隱藏著，這時不是最大化，只有主程式知道顯示後會是
  const hidden = { isMaximized: async () => false } as Window
  const state = new WindowState(hidden, { moved: () => {}, wallpaper: () => {}, flush: async () => {} })
  resized()
  await new Promise((resolve) => setTimeout(resolve))
  expect(state.maximized).toBe(true)
})

test('主程式要結束_操作都送達後才回報', async () => {
  let finish = () => {}
  const flush = () => new Promise<void>((resolve) => (finish = resolve))
  new WindowState({} as Window, { moved: () => {}, wallpaper: () => {}, flush })
  app.commands = []
  app.notify({ type: 'quitting' })
  await Promise.resolve()
  expect(app.commands).toEqual([])
  finish()
  await vi.waitFor(() => expect(app.commands).toEqual(['page_flushed']))
})

test('主程式確認畫面有沒有停住_馬上回覆，不影響其他操作', async () => {
  const flush = vi.fn(async () => {})
  new WindowState({} as Window, { moved: () => {}, wallpaper: () => {}, flush })
  app.commands = []
  app.notify({ type: 'check' })
  expect(app.commands).toEqual(['page_alive'])
  expect(flush).not.toHaveBeenCalled()
})
