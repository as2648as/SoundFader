import { getCurrentWindow } from '@tauri-apps/api/window'
import { mount } from 'svelte'
import './styles/base.css'
import App from './App.svelte'
import { WindowState } from './state/window.svelte.ts'

mount(App, {
  target: document.getElementById('app')!,
  props: { controls: new WindowState(getCurrentWindow()) },
})
