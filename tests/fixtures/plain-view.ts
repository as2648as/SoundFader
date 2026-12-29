/** 測試用的自己畫的排法。直接操作 DOM、不使用 Svelte，證明只靠 `mount` 就能寫。 */
import type { Host } from '../../ui/layout-plugins/view.ts'

/** 可以改變的部分；都是程式碼。 */
interface View {
  id?: string
  name?: string
  /** 放在 `mount` 的最前面，可以用 `{ target, host, options, onerror }`。 */
  before?: string
  /** 自己畫的每一支推桿放好之後執行，可以用 `{ row, id }`。 */
  each?: string
  /** 每次更新時執行，可以用 `host`。 */
  update?: string
  /** 移除時不清除零件與音量表。 */
  careless?: boolean
  /** 其他宣告，例如 `pads: 'own'`。 */
  more?: string
}

/**
 * 每個輸出一排，推桿、數值與靜音鈕都自己畫：點長條的任何位置直接設定音量，另外放上零件的數值輸入。
 * 沒有問題，全部檢查都會通過。
 */
export const plainView = ({ id = 'plain', name = 'Plain', before = '', each = '', update = '', careless = false, more = '' }: View = {}) => `{
  api: 1, id: '${id}', name: { en: '${name}' }, icon: 'M1 1h32v20H1z',
  options: [{ key: 'wide', label: { en: 'Wide' }, type: 'toggle', default: true }],
  ${more}
  mount(target, { host, options }, onerror) {
    window.viewHost = host
    window.viewUpdates = 0
    ${before}
    const root = document.createElement('div')
    root.className = 'plain'
    Object.assign(root.style, { overflow: 'auto', flex: '1', padding: '10px' })
    const cells = new Map()
    const stops = [host.parts.scroll(root, { fade: true }).destroy]
    const make = (parent, tag, css) => {
      const element = document.createElement(tag)
      Object.assign(element.style, css)
      parent.append(element)
      return element
    }
    const add = (id) => {
      const row = make(root, 'div', { display: 'flex', gap: '8px', height: '36px', alignItems: 'center' })
      const label = make(row, 'span', { width: '120px' })
      const bar = make(row, 'div', { width: '200px', height: '20px', position: 'relative', background: '#1fae8f' })
      const cover = make(bar, 'i', { position: 'absolute', inset: '0', background: '#111' })
      const mark = make(bar, 'b', { position: 'absolute', top: '0', width: '3px', height: '20px', background: '#fff' })
      const level = make(row, 'span', { width: '60px' })
      const mute = make(row, 'button', {})
      mute.textContent = 'M'
      bar.dataset.bar = id
      mute.dataset.mute = id
      bar.onclick = (event) => host.setLevel(id, host.dbAt(event.offsetX / bar.clientWidth))
      mute.onclick = () => host.setMute(id, !host.faders[id].muted)
      const parts = [
        host.parts.controls(row, { id, kind: 'channel' }),
        host.parts.controls(level, { id, kind: 'level' }),
      ]
      stops.push(...parts.map((part) => part.destroy), host.meter(id, 'horizontal').cover(cover))
      ${each}
      const cell = { row, label, mark, mute }
      cells.set(id, cell)
      return cell
    }
    const draw = ({ options }) => {
      root.dataset.wide = String(options.wide)
      const ids = host.groups.filter((group) => !group.folded).flatMap((group) => group.faders)
      for (const [id, { row }] of cells) row.style.display = ids.includes(id) ? 'flex' : 'none'
      for (const id of ids) {
        const { name, position, muted, overload } = host.faders[id]
        const { label, mark, mute } = cells.get(id) ?? add(id)
        label.textContent = name
        label.style.color = overload ? 'red' : ''
        mark.style.left = position * 100 + '%'
        mute.setAttribute('aria-pressed', String(muted))
      }
      ${update}
    }
    draw({ options })
    target.append(root)
    return {
      update(props) { window.viewUpdates++; draw(props) },
      unmount() { ${careless ? '' : 'for (const stop of stops) stop()'} },
      ...window.viewHooks,
    }
  },
}`

declare global {
  interface Window {
    /** 目前的排法收到的接口。 */
    viewHost: Host
    /** 主程式呼叫了幾次 `update`。 */
    viewUpdates: number
    viewHooks?: { reveal?: (id: string) => boolean; act?: (key: string, id?: string) => void }
  }
}
