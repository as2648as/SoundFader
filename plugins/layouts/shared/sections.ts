import type { GroupState } from '../../../ui/layout-plugins/view.ts'

export interface Section {
  id: string
  name: string
  outputs: GroupState[]
}

/** 依提供輸出的插件分段；清單與分頁共用。 */
export function sectionsOf(groups: readonly GroupState[]): Section[] {
  const sections = new Map<string, Section>()
  for (const group of groups) {
    const { id, name } = group.source
    const section = sections.get(id)
    if (section) section.outputs.push(group)
    else sections.set(id, { id, name, outputs: [group] })
  }
  return [...sections.values()]
}
