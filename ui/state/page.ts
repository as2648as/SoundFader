/** 主視窗與系統匣小面板開啟畫面時相同的部分。 */
import { invoke } from '@tauri-apps/api/core'
import { watchErrors } from './errors.ts'
import type { ScreenName } from './look.svelte.ts'
import { Panel } from './panel.svelte.ts'
import { importModule } from './tauri-modules.ts'
import { TauriConnection } from './tauri.ts'

/** 連到核心並開始接收資料。看不到畫面時不更新音量表：最小化、縮到系統匣與開機啟動時。 */
export function startPanel(screen: ScreenName): Panel {
  // 建立其他東西以前就開始，一開始的錯誤才不會漏掉
  watchErrors(window, (text) => void invoke('page_error', { text }))
  const panel = new Panel({
    connection: new TauriConnection(),
    languages: navigator.languages,
    nextFrame: (run) => requestAnimationFrame(run),
    now: () => performance.now(),
    importModule,
    screen,
  })
  panel.setVisible(!document.hidden)
  panel.start()
  document.addEventListener('visibilitychange', () => panel.setVisible(!document.hidden))
  return panel
}

/** 視窗要等畫面都畫好才顯示，才不會先閃過空白。`drawn` 在面板準備好之後執行。 */
export async function reportReady(panel: Panel, drawn: () => Promise<unknown> | null = () => null) {
  // 要等目前的樣式與排法載入，否則會先閃過備用的
  while (!panel.ready || panel.look.stylePending || panel.look.layoutPending) await new Promise((resolve) => setTimeout(resolve, 10))
  await drawn()
  // 再等一次更新，畫面才是最新的
  setTimeout(() => void invoke('page_ready'), 50)
}
