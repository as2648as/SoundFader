import { t } from '../i18n/index.svelte.ts'
import { groupsOf } from './master.ts'
import type { Panel } from './panel.svelte.ts'
import { seenOn, type ScreenName } from './screens.ts'
import type { Icon } from './view.ts'

/** 一個已隱藏的項目。新的種類只要在 hiddenItems 加上一段，清單不必改。 */
export interface HiddenItem {
  key: string
  icon: Icon
  name: string
  /** 種類，或在哪些群組。 */
  note: string
  show: () => void
}

/** 某個插件在一個畫面上已隱藏的輸出與推桿，包含目前沒有連接或沒在執行的。 */
export function hiddenOn(screen: ScreenName, panel: Panel, plugin: string): HiddenItem[] {
  const { groups, faders, plugins } = seenOn(screen, panel.snapshot)
  const on = screen === 'main' ? {} : { screen }
  // 小面板的清單不分插件，輸出要寫出屬於哪一個
  const source = screen === 'main' ? null : panel.say(plugins[plugin].name)
  const noteOf = (...parts: (string | null | false | undefined)[]) => parts.filter(Boolean).join(' · ')

  const hiddenGroups = Object.values(groups)
    .filter((group) => group.plugin === plugin && group.hidden)
    .map((group) => ({
      key: `group ${group.id}`,
      icon: panel.iconOf(group.icon),
      name: panel.nameOfGroup(group),
      note: noteOf(t('hiddenGroup'), source, group.availability === 'absent' && t('notConnected')),
      show: () => panel.run('group.update', { id: group.id, hidden: false, ...on }),
    }))

  const hiddenFaders = Object.values(faders)
    .filter((fader) => fader.plugin === plugin && fader.hidden)
    .map((fader) => {
      const group = groups[fader.group]
      return {
        key: `fader ${fader.id}`,
        icon: panel.iconOf(fader.icon),
        name: panel.nameOfFader(fader),
        note: noteOf(group && panel.nameOfGroup(group), fader.availability === 'absent' && t('notInUse')),
        show: () => panel.run('fader.update', { id: fader.id, hidden: false, ...on }),
      }
    })

  return [...hiddenGroups, ...hiddenFaders]
}

/** 插件頁列出的：主畫面已隱藏的輸出與推桿，以及每個畫面共用的選項項目。 */
export function hiddenItems(panel: Panel, plugin: string): HiddenItem[] {
  const { faders, options } = panel.snapshot
  const own = Object.values(options).filter((option) => option.plugin === plugin)

  // 多個選項共用的項目，例如每個裝置的虛擬音效格式，只列一次；重新顯示時套用到所有選項
  const shared = new Map<string, HiddenItem>()
  for (const option of own) {
    for (const item of option.displaySet ? option.items : []) {
      const key = `choice ${option.displaySet!.id} ${item.id}`
      if (item.listed || shared.has(key)) continue
      shared.set(key, {
        key,
        icon: panel.iconOf(null),
        name: panel.say(item.name),
        note: [option.name, item.note].filter((text) => text !== null).map(panel.say).join(' · '),
        show: () => panel.run('option.item.update', { id: option.id, item: item.id, hidden: false }),
      })
    }
  }

  // 其他選項各自隱藏
  const hiddenChoices = own
    .filter((option) => !option.displaySet)
    .flatMap((option) => {
      const places = groupsOf(panel.snapshot, option)
      const owner = places[0] ?? option.targets.map((id) => faders[id]).find((item) => item !== undefined)
      return option.items
        .filter((item) => !item.listed)
        .map((item) => ({
          key: `choice ${option.id} ${item.id}`,
          icon: panel.iconOf(owner?.icon ?? null),
          name: panel.say(item.name),
          note: [panel.say(option.name), ...places.map(panel.nameOfGroup)].join(' · '),
          show: () => panel.run('option.item.update', { id: option.id, item: item.id, hidden: false }),
        }))
    })

  return [...hiddenOn('main', panel, plugin), ...shared.values(), ...hiddenChoices]
}
