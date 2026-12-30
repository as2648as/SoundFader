import { t } from '../i18n/index.svelte.ts'
import type { Panel } from './panel.svelte.ts'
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

/** 某個插件已隱藏的群組、推桿與選項的項目，包含目前沒有連接或沒在執行的。 */
export function hiddenItems(panel: Panel, plugin: string): HiddenItem[] {
  const { groups, faders, options } = panel.snapshot

  const hiddenGroups = Object.values(groups)
    .filter((group) => group.plugin === plugin && group.hidden)
    .map((group) => ({
      key: `group ${group.id}`,
      icon: panel.iconOf(group.icon),
      name: panel.nameOfGroup(group),
      note: [t('hiddenGroup'), group.availability === 'absent' && t('notConnected')].filter(Boolean).join(' · '),
      show: () => panel.run('group.update', { id: group.id, hidden: false }),
    }))

  const hiddenFaders = Object.values(faders)
    .filter((fader) => fader.plugin === plugin && fader.hidden && !fader.master)
    .map((fader) => {
      const group = groups[fader.group]
      return {
        key: `fader ${fader.id}`,
        icon: panel.iconOf(fader.icon),
        name: fader.name ?? fader.defaultNames.map(panel.say).join(),
        note: [group && panel.nameOfGroup(group), fader.availability === 'absent' && t('notInUse')].filter(Boolean).join(' · '),
        show: () => panel.run('fader.update', { id: fader.id, hidden: false }),
      }
    })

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
      const owner = option.targets.map((id) => groups[id] ?? faders[id]).find((item) => item !== undefined)
      const places = option.targets.map((id) => groups[id]).filter((group) => group !== undefined)
      return option.items
        .filter((item) => item.hidden)
        .map((item) => ({
          key: `choice ${option.id} ${item.id}`,
          icon: panel.iconOf(owner?.icon ?? null),
          name: panel.say(item.name),
          note: [panel.say(option.name), ...places.map(panel.nameOfGroup)].join(' · '),
          show: () => panel.run('option.item.update', { id: option.id, item: item.id, hidden: false }),
        }))
    })

  return [...hiddenGroups, ...hiddenFaders, ...shared.values(), ...hiddenChoices]
}
