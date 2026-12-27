import { getCurrentWindow } from '@tauri-apps/api/window'
import { mount } from 'svelte'
import './styles/base.css'
import Main from './Main.svelte'
import { Panel } from './state/panel.svelte.ts'
import { TauriConnection } from './state/tauri.ts'
import { WindowState } from './state/window.svelte.ts'

const panel = new Panel({
  connection: new TauriConnection(),
  languages: navigator.languages,
  nextFrame: (run) => requestAnimationFrame(run),
  now: () => performance.now(),
})
panel.start()

// 看不到畫面時不更新音量表：最小化，以及之後的縮到系統匣
document.addEventListener('visibilitychange', () => panel.setVisible(!document.hidden))

mount(Main, {
  target: document.getElementById('app')!,
  props: { panel, controls: new WindowState(getCurrentWindow()) },
})
