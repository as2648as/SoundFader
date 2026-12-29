import type { Size } from '../layout/popup.ts'

const sizeOf = ({ offsetWidth, offsetHeight }: HTMLElement): Size => ({ width: offsetWidth, height: offsetHeight })

/** 依內容的大小決定浮動視窗放在哪裡，內容或視窗的大小改變時重新決定；回傳停止的函式。 */
export function keepPlaced(element: HTMLElement, place: (popup: Size, panel: Size) => { left: number; top: number }): () => void {
  const panel = element.offsetParent as HTMLElement
  const update = () => {
    const { left, top } = place(sizeOf(element), sizeOf(panel))
    Object.assign(element.style, { left: `${left}px`, top: `${top}px` })
  }
  update()
  const resized = new ResizeObserver(update)
  for (const one of [element, panel]) resized.observe(one)
  return () => resized.disconnect()
}
