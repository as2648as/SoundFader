/** 系統匣的小面板。和主視窗是兩個畫面，各自連到核心，所以內容一定相同。 */
import { mount } from 'svelte'
import './styles/base.css'
import Flyout from './Flyout.svelte'
import { reportReady, startPanel } from './state/page.ts'
import { FlyoutState } from './state/window.svelte.ts'

const panel = startPanel('flyout')
// 開著時不能自動重新啟動
document.addEventListener('visibilitychange', () => panel.run('page.activity', { busy: !document.hidden }))

const controls = new FlyoutState(() => panel.flush())
mount(Flyout, { target: document.getElementById('app')!, props: { panel, controls } })
void reportReady(panel)
