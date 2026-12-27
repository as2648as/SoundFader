export const padElement = (id: string) => document.querySelector<HTMLElement>(`[data-pad=${CSS.escape(id)}]`)

/** 暫時套用大小與字級，量測文字放不放得下，再改回來。 */
export function textFits(button: HTMLElement, size: { w: number; h: number; fontSize: number }): boolean {
  const { style } = button
  const before = { w: style.getPropertyValue('--w'), h: style.getPropertyValue('--h'), fontSize: style.fontSize }
  const apply = ({ w, h, fontSize }: { w: string; h: string; fontSize: string }) => {
    style.setProperty('--w', w)
    style.setProperty('--h', h)
    style.fontSize = fontSize
  }
  apply({ w: String(size.w), h: String(size.h), fontSize: `${size.fontSize}px` })
  const label = button.firstElementChild as HTMLElement
  const fits = label.scrollWidth <= label.clientWidth + 1 && label.offsetHeight <= button.clientHeight - 2
  apply(before)
  return fits
}
