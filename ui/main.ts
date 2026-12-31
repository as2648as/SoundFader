import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { mount } from 'svelte'
import './styles/base.css'
import Main from './Main.svelte'
import { watchErrors } from './state/errors.ts'
import { Panel } from './state/panel.svelte.ts'
import { Scenery } from './state/scenery.svelte.ts'
import { tauriScenery } from './state/tauri-scenery.ts'
import { importModule } from './state/tauri-modules.ts'
import { TauriConnection } from './state/tauri.ts'
import { WindowState } from './state/window.svelte.ts'

// 建立其他東西以前就開始，一開始的錯誤才不會漏掉
watchErrors(window, (text) => void invoke('page_error', { text }))

const panel = new Panel({
  connection: new TauriConnection(),
  languages: navigator.languages,
  nextFrame: (run) => requestAnimationFrame(run),
  now: () => performance.now(),
  importModule,
})
const scenery = new Scenery(tauriScenery)

// 看不到畫面時不更新音量表：最小化與縮到系統匣。開機啟動時一開始就看不到
panel.setVisible(!document.hidden)
panel.start()
document.addEventListener('visibilitychange', () => panel.setVisible(!document.hidden))
addEventListener('resize', () => scenery.moved())

const controls = new WindowState(getCurrentWindow(), {
  moved: (origin) => scenery.moved(origin),
  wallpaper: () => {
    if (panel.ready && panel.settings.background.source === 'mica') void scenery.showWallpaper(panel.settings.background.mica)
  },
  flush: () => panel.flush(),
})
mount(Main, { target: document.getElementById('app')!, props: { panel, scenery, controls } })

/** 背景算得太慢時先顯示面板，背景之後再補上。 */
const BACKDROP_LIMIT = 3000

/** 要等目前的樣式與排法載入，否則會先閃過備用的。 */
const isWaiting = () => !panel.ready || panel.stylePending || panel.layoutPending

/** 視窗要等面板與背景都畫好才顯示，才不會先閃過空白。 */
async function reportReady() {
  while (isWaiting()) await new Promise((resolve) => setTimeout(resolve, 10))
  const { source, mica, image } = panel.settings.background
  let drawn: Promise<void> | null = null
  if (source === 'mica') drawn = scenery.showWallpaper(mica)
  if (source === 'image' && panel.remembered.image !== null) drawn = scenery.showImage(image)
  if (drawn) await Promise.race([drawn, new Promise((resolve) => setTimeout(resolve, BACKDROP_LIMIT))])
  // 再等一次更新，畫面才包含剛算好的背景
  setTimeout(() => void invoke('page_ready'), 50)
}
void reportReady()
