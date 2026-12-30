/** 測試用的樣式模組。直接操作 DOM、不使用 Svelte，也證明主程式不在意插件用什麼寫成。 */
import type { Page } from '@playwright/test'
import { enableExternal } from './fake-layouts.ts'

/** 可以改變的部分；都是程式碼，在 `draw` 裡執行。 */
interface Parts {
  id?: string
  /** 放上去之前執行，可以用 `{ target, props, onerror, parts, style }`。 */
  before?: string
  /** 全部放好之後執行。 */
  after?: string
  /** 每次更新時執行，可以用 `channel`。 */
  update?: string
  size?: string
  /** 寫在完整形式後面的宣告，例如 `compact`。 */
  more?: string
}

/** 名稱、數值、操作區與按鈕由上往下 (橫向由左往右) 排的樣式；沒有問題，全部檢查都會通過。 */
export const plainStyle = ({ id = 'plain', before = '', after = '', update = '', size = '', more = '' }: Parts = {}) => `{
  api: 1, id: '${id}', name: { en: '${id}' },
  solo: 'button',
  full: { size: ({ horizontal }) => (${size || "horizontal ? { min: [240, 40], natural: [320, 40] } : { min: [70, 200], natural: [90, 240] }"}),
  mount(target, props, onerror) {
    const { controls, meter } = props
    const root = document.createElement('div')
    const parts = {}
    const stops = []
    const make = (name, tag, css) => {
      const element = document.createElement(tag)
      Object.assign(element.style, css)
      root.append(element)
      return (parts[name] = element)
    }
    make('title', 'div', { overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', minHeight: '24px', maxWidth: '100%', flex: 'none' })
    make('level', 'span', { width: '56px', flex: 'none' })
    // 主程式會把文字換成輸入框，所以之後只改這個文字節點
    const text = document.createTextNode('')
    parts.level.append(text)
    make('fader', 'div', { flex: '1', background: '#234', position: 'relative', minWidth: '40px', minHeight: '40px' })
    make('mute', 'button', { width: '26px', minHeight: '26px', padding: '0', flex: 'none' })
    make('solo', 'button', { width: '26px', minHeight: '26px', padding: '0', flex: 'none' })
    const cover = document.createElement('i')
    Object.assign(cover.style, { position: 'absolute', inset: '0', background: '#111' })
    parts.fader.append(cover)
    ${before}
    const draw = ({ channel }) => {
      Object.assign(root.style, { display: 'flex', flexDirection: channel.horizontal ? 'row' : 'column', alignItems: channel.horizontal ? 'center' : 'stretch', gap: '4px', color: channel.overload ? 'red' : '' })
      parts.fader.style.minHeight = channel.horizontal ? '30px' : '40px'
      text.nodeValue = channel.level
      if (parts.title.textContent !== channel.title) parts.title.textContent = channel.title
      parts.title.style.width = channel.horizontal ? '70px' : ''
      parts.title.style.display = channel.horizontal && (channel.place === 'folded' || channel.place === 'line') ? 'none' : ''
      parts.mute.style.background = channel.muted ? 'red' : ''
      parts.mute.style.display = channel.hasMute ? '' : 'none'
      parts.solo.style.background = channel.soloed ? 'gold' : ''
      parts.solo.style.display = channel.hasSolo ? '' : 'none'
      ${update}
    }
    draw(props)
    target.append(root)
    for (const [name, attach] of Object.entries(controls)) if (parts[name]) stops.push(attach(parts[name]))
    stops.push(meter.cover(cover))
    ${after}
    return { update: draw, unmount: () => { stops.forEach((stop) => stop?.()); root.remove() } }
  } },
  ${more}
}`

/** 只有數字的精簡形式，接在 `more`。`update` 每次更新時執行，可以用 `root` 與 `channel`。 */
export const plainCompact = (update = '', isPlaced = true) => `compact: {
  size: { min: [40, 24], natural: [48, 24] },
  mount(target, props) {
    const root = document.createElement('b')
    Object.assign(root.style, { display: 'grid', placeItems: 'center' })
    root.style.setProperty('--drag-length', '160px')
    const draw = ({ channel }) => { root.textContent = channel.level; ${update} }
    draw(props)
    target.append(root)
    const stop = ${isPlaced} ? props.controls.fader(root) : undefined
    return { update: draw, unmount: () => { stop?.(); root.remove() } }
  },
},`

export const styleModule = (...styles: string[]) => `export default [${styles.join(', ')}]`

/** 加入並選用外部樣式；`code` 是建置後的模組。 */
export async function useExternalStyle(page: Page, code: string, style: string) {
  await page.evaluate(async (text) => {
    const url = URL.createObjectURL(new Blob([text], { type: 'text/javascript' }))
    window.externalStyles = (await import(/* @vite-ignore */ url)).default
  }, code)
  await enableExternal(page, 'styles')
  await page.evaluate((id) => window.panel.updateSettings({ style: `external/${id}` }), style)
}
