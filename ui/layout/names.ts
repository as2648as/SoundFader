/** 省略結尾括號內的文字；裝置名稱的括號裡可能還有括號，例如「喇叭 (Realtek(R) Audio)」。 */
export function shortName(name: string): string {
  if (!name.endsWith(')')) return name
  let depth = 0
  for (let at = name.length - 1; at >= 0; at--) {
    if (name[at] === ')') depth++
    else if (name[at] === '(' && --depth === 0) return name.slice(0, at).trimEnd() || name
  }
  return name
}

/** 各輸出顯示的名稱。同一個插件裡縮短後同名的分不出來，所以維持完整名稱。 */
export function shortNames(outputs: readonly { name: string; source: { id: string } }[]): string[] {
  const names = outputs.map(({ name, source }) => ({ short: shortName(name), plugin: source.id }))
  return names.map(({ short, plugin }, index) =>
    names.some((other, at) => at !== index && other.plugin === plugin && other.short === short)
      ? outputs[index].name
      : short,
  )
}
