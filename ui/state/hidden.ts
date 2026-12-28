import { t } from '../i18n/index.svelte.ts'
import type { Fader } from './api.ts'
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

  // 同一個程式在各裝置的推桿一起隱藏，只列一次
  const programs = new Map<string, Fader[]>()
  for (const fader of Object.values(faders)) {
    if (fader.plugin !== plugin || !fader.hidden || fader.master) continue
    const id = fader.identity ?? fader.id
    programs.set(id, [...(programs.get(id) ?? []), fader])
  }
  const hiddenFaders = [...programs.values()].map((same) => {
    const [first] = same
    const present = same.filter((fader) => fader.availability !== 'absent')
    const places = present.map((fader) => groups[fader.group]).filter((group) => group !== undefined)
    return {
      key: `fader ${first.id}`,
      icon: panel.iconOf(first.icon),
      name: first.name ?? first.defaultNames.map(panel.say).join(' + '),
      note: places.length > 0 ? places.map(panel.nameOfGroup).join(t('listSeparator')) : t('notRunning'),
      show: () => panel.run('fader.update', { id: first.id, hidden: false }),
    }
  })

  // 例如裝置不支援的虛擬音效格式；每個裝置各自隱藏
  const hiddenChoices = Object.values(options)
    .filter((option) => option.plugin === plugin)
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

  return [...hiddenGroups, ...hiddenFaders, ...hiddenChoices]
}
