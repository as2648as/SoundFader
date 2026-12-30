import type { Attachment } from 'svelte/attachments'

interface Press {
  /** 回傳 false 時沒有按下，也就不必放開。 */
  down: (element: HTMLElement) => boolean
  up: () => void
  /** 失去焦點時仍按著，例如焦點移到它開啟的選單。 */
  keeps?: () => boolean
}

/**
 * 按下時就執行，放開時再通知一次，不管滑出、失去焦點或元素消失。
 * 只送出點擊的來源 (例如螢幕閱讀器)，當成按下後馬上放開。
 */
export const pressing =
  ({ down, up, keeps }: Press): Attachment<HTMLElement> =>
  (element) => {
    let isHeld = false
    /** 這次點擊已經在按下時處理過。 */
    let isHandled = false

    const press = () => {
      if (!isHeld) isHeld = down(element)
    }
    const letGo = () => {
      if (!isHeld) return
      isHeld = false
      up()
    }

    const listeners = new AbortController()
    const options = { signal: listeners.signal }
    element.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return
      isHandled = true
      // 滑出後再放開也收得到；先取得焦點，瀏覽器之後才不會把焦點從剛開啟的選單搶回來
      element.setPointerCapture(event.pointerId)
      element.focus({ preventScroll: true })
      press()
    }, options)
    element.addEventListener('mousedown', (event) => event.preventDefault(), options)
    element.addEventListener('pointerup', letGo, options)
    element.addEventListener('pointercancel', () => {
      isHandled = false
      letGo()
    }, options)
    element.addEventListener('keydown', (event) => {
      if (event.key !== ' ' && event.key !== 'Enter') return
      // 不讓瀏覽器在放開時再點擊一次
      event.preventDefault()
      if (!event.repeat) press()
    }, options)
    element.addEventListener('blur', () => !keeps?.() && letGo(), options)
    element.addEventListener('click', (event) => {
      if (!isHandled || event.detail === 0) {
        press()
        letGo()
      }
      isHandled = false
    }, options)
    // 焦點可能已經移到別的元素
    addEventListener('keyup', (event) => (event.key === ' ' || event.key === 'Enter') && letGo(), options)
    addEventListener('blur', letGo, options)
    return () => {
      listeners.abort()
      letGo()
    }
  }
