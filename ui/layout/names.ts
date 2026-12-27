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
