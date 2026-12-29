export interface Section<T> {
  id: string
  name: string
  outputs: T[]
}

/** 依提供輸出的插件分段。 */
export function sectionsOf<T extends { source: { id: string; name: string } }>(outputs: readonly T[]): Section<T>[] {
  const sections = new Map<string, Section<T>>()
  for (const output of outputs) {
    const { id, name } = output.source
    const section = sections.get(id)
    if (section) section.outputs.push(output)
    else sections.set(id, { id, name, outputs: [output] })
  }
  return [...sections.values()]
}
