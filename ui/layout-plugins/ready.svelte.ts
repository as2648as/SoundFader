/** 把自己畫的排法包成主程式使用的樣子；由建置工具加到用 Svelte 寫的排法插件裡，插件作者不必使用。 */
import { flushSync, mount, unmount, type Component } from 'svelte'
import Boundary from '../plugin-modules/Boundary.svelte'
import { createSheet } from '../plugin-modules/sheet.ts'
import type { Layout, LayoutPlugin } from './api.ts'
import type { Host, HostState, ReadyView, ViewLayout } from './view.ts'

const STATES = [
  'language', 'groups', 'selected', 'faders', 'pads', 'options', 'switches', 'commands', 'scenes', 'editing', 'data',
] as const satisfies (keyof HostState)[]

/** 會改變的一個值；每一項分開，改變時只更新用到它的地方。 */
function changing<T>(initial: T) {
  let value = $state.raw(initial)
  return { get: () => value, set: (next: T) => (value = next) }
}

function ready({ component, ...layout }: ViewLayout, use: () => () => void): ReadyView {
  return {
    ...layout,
    mount(target, { host, options }, onerror) {
      const states = STATES.map((name) => [name, changing<unknown>(host[name])] as const)
      const shownOptions = changing(options)
      const live = Object.create(
        host,
        Object.fromEntries(states.map(([name, { get }]) => [name, { get, enumerable: true }])),
      ) as Host
      const props = {
        host: live,
        get options() {
          return shownOptions.get()
        },
      }
      const release = use()
      const instance = flushSync(() => mount(Boundary, { target, props: { component: component as Component<any>, props, onerror } }))
      return {
        update: ({ options }) =>
          flushSync(() => {
            for (const [name, { set }] of states) set(host[name])
            shownOptions.set(options)
          }),
        unmount() {
          void unmount(instance)
          release()
        },
        reveal: (id) => instance.exported()?.reveal?.(id) ?? false,
        act: (key, id) => instance.exported()?.act?.(key, id),
        can: (key, id) => instance.exported()?.can?.(key, id) ?? true,
      }
    },
  }
}

/** `css` 是所有元件的樣式。只算位置的排法不必包裝。 */
export function readyLayouts(layouts: readonly (LayoutPlugin | ViewLayout)[], css = ''): Layout[] {
  const use = createSheet(css)
  return layouts.map((layout) => ('component' in layout ? ready(layout, use) : layout))
}
