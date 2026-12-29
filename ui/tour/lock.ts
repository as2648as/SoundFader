/** 教學期間，滑鼠與鍵盤只能到卡片、標題列與可以操作的目標；其他部分設成 inert。 */
export class Lock {
  #locked = new Set<Element>()

  /** `open` 是可以操作的元素；畫面隨時會增減元素，所以要反覆呼叫。 */
  update(root: Element, open: readonly Element[]) {
    /** 可以操作的元素與它們的上層。 */
    const path = new Set<Element>()
    for (const element of open) {
      for (let at: Element | null = element; at && at !== root; at = at.parentElement) path.add(at)
    }
    const wanted = new Set<Element>()
    const visit = (parent: Element) => {
      for (const child of parent.children) {
        if (!path.has(child)) wanted.add(child)
        else if (!open.includes(child)) visit(child)
      }
    }
    visit(root)
    for (const element of this.#locked) if (!wanted.has(element)) this.#release(element)
    for (const element of wanted) {
      if (element.hasAttribute('inert')) continue
      element.setAttribute('inert', '')
      this.#locked.add(element)
    }
  }

  clear() {
    for (const element of this.#locked) this.#release(element)
  }

  #release(element: Element) {
    element.removeAttribute('inert')
    this.#locked.delete(element)
  }
}
