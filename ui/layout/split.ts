/**
 * 設定的 `split` 欄位：把 1 到 `size` 切成幾段。
 * 值寫成 `1,2,3-4`，由小到大而且不重疊；只有使用者指定的，其他的用插件判斷的。
 */

export interface Span {
  first: number
  last: number
}

/** `unused` 是插件還沒有列出來的。 */
export interface Part extends Span {
  by: 'user' | 'auto' | 'unused'
}

const parse = (text: string): Span[] =>
  text === ''
    ? []
    : text.split(',').map((part) => {
        const [first, last = first] = part.split('-').map(Number)
        return { first, last }
      })

const format = (spans: readonly Span[]) =>
  [...spans]
    .sort((a, b) => a.first - b.first)
    .map(({ first, last }) => (first === last ? `${first}` : `${first}-${last}`))
    .join(',')

/** 去掉 `other` 之後，前面與後面剩下的。 */
const without = (span: Span, other: Span): Span[] =>
  [
    { first: span.first, last: Math.min(span.last, other.first - 1) },
    { first: Math.max(span.first, other.last + 1), last: span.last },
  ].filter(({ first, last }) => first <= last)

/** 目前的切法，涵蓋 1 到 `size`；沒有列出來的一個一段。 */
export function partsOf(size: number, auto: string | null, value: string): Part[] {
  const fixed = parse(value).filter(({ first }) => first <= size)
  const cut = (spans: Span[], others: readonly Span[]) =>
    others.reduce((rest, other) => rest.flatMap((span) => without(span, other)), spans)
  const found = cut(parse(auto ?? ''), fixed).filter(({ first }) => first <= size)
  const single = Array.from({ length: size }, (_, index) => ({ first: index + 1, last: index + 1 }))
  const tag = (spans: Span[], by: Part['by']) => spans.map((span) => ({ ...span, last: Math.min(span.last, size), by }))
  return [...tag(fixed, 'user'), ...tag(found, 'auto'), ...tag(cut(single, [...fixed, ...found]), 'unused')].sort(
    (a, b) => a.first - b.first,
  )
}

/** 指定這幾段；和它們重疊的只剩下沒有重疊的部分。 */
export const fix = (value: string, spans: readonly Span[]) =>
  format([...spans.reduce((rest, span) => rest.flatMap((old) => without(old, span)), parse(value)), ...spans])

/** 不再指定從 `first` 開始的這一段。 */
export const release = (value: string, first: number) => format(parse(value).filter((span) => span.first !== first))
