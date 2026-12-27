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
// 看不到畫面時不更新音量表：最小化與縮到系統匣。開機啟動時一開始就看不到
panel.setVisible(!document.hidden)
panel.start()
document.addEventListener('visibilitychange', () => panel.setVisible(!document.hidden))

mount(Main, {
  target: document.getElementById('app')!,
  props: { panel, controls: new WindowState(getCurrentWindow()) },
})
