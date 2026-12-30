/** 把樣式的元件包成主程式使用的樣子；由建置工具加到每個樣式插件裡，插件作者不必使用。 */
import { flushSync, mount, unmount, type Component } from 'svelte'
import Boundary from '../plugin-modules/Boundary.svelte'
import { createSheet } from '../plugin-modules/sheet.ts'
import type { FaderStyle, FaderStyleProps, Ready, ReadyStyle } from './api.ts'

/** `css` 是所有元件的樣式；主程式自己的備用樣式已經有樣式表，不必提供。 */
export function readyStyles(styles: readonly FaderStyle[], css = ''): ReadyStyle[] {
  const use = createSheet(css)

  const ready = <Form extends { component: Component<FaderStyleProps> }>({ component, ...form }: Form): Ready<Form> => ({
    ...form,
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
      const instance = flushSync(() => mount(Boundary, { target, props: { component: component as Component<any>, props, onerror } }))
      return {
        update: (next) => flushSync(() => (shown = next)),
        unmount() {
          void unmount(instance)
          release()
        },
      }
    },
  })

  return styles.map(({ full, compact, ...style }) => ({
    ...style,
    ...(full && { full: ready(full) }),
    ...(compact && { compact: ready(compact) }),
  }))
}
