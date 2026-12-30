import type { Fader, Group, Option, Snapshot } from './api.ts'

/** 群組的總推桿；不是每個群組都有。 */
export const masterOf = (faders: Snapshot['faders'], group: Group): Fader | undefined =>
  group.faders.map((id) => faders[id]).find((fader) => fader?.master)

/** 群組，或總推桿所在的群組。總推桿的選單與側欄就是群組的。 */
export function groupOf({ groups, faders }: Pick<Snapshot, 'groups' | 'faders'>, id: string): Group | undefined {
  const fader = faders[id]
  return groups[id] ?? (fader?.master ? groups[fader.group] : undefined)
}

/** 選項屬於哪些群組；屬於群組的選項在總推桿上。 */
export const groupsOf = (snapshot: Pick<Snapshot, 'groups' | 'faders'>, option: Pick<Option, 'targets'>): Group[] =>
  option.targets.map((id) => groupOf(snapshot, id)).filter((group) => group !== undefined)
