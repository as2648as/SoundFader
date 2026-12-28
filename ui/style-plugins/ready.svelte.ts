/** 把樣式的元件包成主程式使用的樣子；由建置工具加到每個樣式插件裡，插件作者不必使用。 */
import { flushSync, mount, unmount } from 'svelte'
import type { FaderStyle, ReadyStyle } from './api.ts'
import Boundary from './Boundary.svelte'

/** 有樣式在畫面上時才加入樣式表；回傳移除的函式。內容安全政策會擋下 `<style>`，所以用 adoptedStyleSheets。 */
function createSheet(css: string): () => () => void {
  let sheet: CSSStyleSheet | null = null
  let users = 0
  return () => {
    if (css === '') return () => {}
    if (!sheet) {
      sheet = new CSSStyleSheet()
      sheet.replaceSync(css)
    }
    if (users++ === 0) document.adoptedStyleSheets.push(sheet)
    return () => {
      if (--users === 0) document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== sheet)
    }
  }
}

/** `css` 是所有元件的樣式；主程式自己的備用樣式已經有樣式表，不必提供。 */
export function readyStyles(styles: readonly FaderStyle[], css = ''): ReadyStyle[] {
  const use = createSheet(css)
  return styles.map(({ component, ...style }) => ({
    ...style,
    mount(target, { channel, options, controls, meter }, onerror) {
      let shown = $state.raw({ channel, options })
      const release = use()
      const props = {
        get channel() {
          return shown.channel
        },
        get options() {
          return shown.options
        },
        controls,
        meter,
      }
      const instance = flushSync(() => mount(Boundary, { target, props: { component, props, onerror } }))
      return {
        update: (next) => flushSync(() => (shown = next)),
        unmount() {
          void unmount(instance)
          release()
        },
      }
    },
  }))
}
