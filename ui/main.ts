import { getCurrentWindow } from '@tauri-apps/api/window'
import { mount } from 'svelte'
import './styles/base.css'
import Main from './Main.svelte'
import { reportReady, startPanel } from './state/page.ts'
import { Scenery } from './state/scenery.svelte.ts'
import { tauriScenery } from './state/tauri-scenery.ts'
import { WindowState } from './state/window.svelte.ts'

const panel = startPanel('layout')
const scenery = new Scenery(tauriScenery)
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

void reportReady(panel, () => {
  const { source, mica, image } = panel.settings.background
  let drawn: Promise<void> | null = null
  if (source === 'mica') drawn = scenery.showWallpaper(mica)
  if (source === 'image' && panel.remembered.image !== null) drawn = scenery.showImage(image)
  return drawn && Promise.race([drawn, new Promise((resolve) => setTimeout(resolve, BACKDROP_LIMIT))])
})
