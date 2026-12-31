/** 測試用的小工具，都是程式碼；直接操作 DOM、不使用 Svelte，證明只靠 `mount` 就能寫。 */

/** 自己走的時鐘。`window.clockTicks` 是走了幾次，用來確認沒有顯示時不執行。 */
export const clockWidget = `{
  api: 1, id: 'clock', name: { en: 'Clock', 'zh-TW': '時鐘' },
  options: [{ id: 'seconds', name: { en: 'Seconds', 'zh-TW': '顯示秒' }, type: 'switch', default: true }],
  mount(target, { host, options }) {
    const draw = () => {
      const [hours, minutes, seconds] = new Date().toTimeString().slice(0, 8).split(':')
      return { text: [hours, minutes, ...(options.seconds ? [seconds] : [])].join(':'), tip: 'Now' }
    }
    const chip = host.parts.chip(target, draw())
    const timer = setInterval(() => {
      window.clockTicks = (window.clockTicks ?? 0) + 1
      chip.update(draw())
    }, 100)
    return {
      update(props) {
        options = props.options
        chip.update(draw())
      },
      unmount: () => clearInterval(timer),
    }
  },
}`

interface Chip {
  id: string
  name?: string
  /** 宣告預設不顯示。 */
  hidden?: boolean
  /** 放在 `mount` 的最前面，可以用 `{ target, host, options, onerror }`。 */
  before?: string
  /** 零件的內容。 */
  chip?: string
  /** 每次更新時執行，可以用 `host` 與 `chip`。 */
  update?: string
}

/** 用現成零件畫一塊內容的小工具。 */
export const chipWidget = ({ id, name = id, hidden, before = '', chip = `{ text: '${id}' }`, update = '' }: Chip) => `{
  api: 1, id: '${id}', name: { en: ${JSON.stringify(name)} }, hidden: ${hidden},
  mount(target, { host, options }, onerror) {
    window.widgetHost = host
    ${before}
    const chip = host.parts.chip(target, ${chip})
    return { update() { ${update} }, unmount: chip.destroy }
  },
}`

declare global {
  interface Window {
    clockTicks?: number
    /** 最後放上的小工具收到的接口。 */
    widgetHost: import('../../ui/layout-plugins/view.ts').Host
  }
}
