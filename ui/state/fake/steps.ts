/** 假核心的逐步復原：規則和核心相同，只還原當時改過、之後沒有再改的部分。 */

type Fields = Record<string, unknown>

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)
const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null && !Array.isArray(value)

/** 第 1 層是推桿、按鈕等分類，第 2 層是一支推桿或一顆按鈕，再往下是欄位。 */
const WHOLE = 2

/** 還原後的內容；沒有可以還原的部分時和 `current` 相同。undefined 是不存在。 */
export function revert<T>(before: T, after: T, current: T, depth = 0): T {
  if (same(before, after)) return current
  // 當時新增的推桿或按鈕整個拿掉；欄位只拿掉之後沒有再改的
  if (before === undefined && depth <= WHOLE) return before
  if (before === undefined && isFields(after) && isFields(current)) {
    const left = Object.entries(current)
      .map(([name, value]) => [name, revert(undefined, after[name], value, depth + 1)] as const)
      .filter(([, value]) => value !== undefined)
    return (left.length > 0 ? Object.fromEntries(left) : undefined) as T
  }
  if (isFields(before) && isFields(after) && isFields(current)) {
    const names = new Set([...Object.keys(before), ...Object.keys(current)])
    const entries = [...names].map((name) => [name, revert(before[name], after[name], current[name], depth + 1)] as const)
    return Object.fromEntries(entries.filter(([, value]) => value !== undefined)) as T
  }
  return same(after, current) ? before : current
}

interface Step<T> {
  id: string
  before: T
  after: T
  /** 已經說明過不能復原，再按時改退回更早的。 */
  refused: boolean
}

/** 編輯版面的步驟；`T` 是版面的內容。 */
export class Steps<T> {
  #steps: Step<T>[] = []
  /** 之後的修改仍算在這一步。 */
  #current: Omit<Step<T>, 'refused'> | null = null

  get count() {
    return this.#steps.length
  }

  /** 之後的修改算新的一步。 */
  next() {
    this.#current = null
  }

  /** 回傳這一步的代號。 */
  add(before: T, after: T, newId: () => string): string {
    const current = this.#current && same(this.#current.after, before) ? this.#current : { id: newId(), before }
    const { id } = current
    this.#current = { ...current, after }
    this.#steps = this.#steps.filter((step) => step.id !== id)
    if (!same(current.before, after)) this.#steps.push({ ...this.#current, refused: false })
    return id
  }

  has = (id: string) => this.#steps.some((step) => step.id === id)

  /** `restore` 換成還原後的內容，不能換時丟出錯誤，這一步仍保留。回傳有沒有改變。 */
  undo(id: string, current: T, restore: (next: T) => void): boolean {
    this.next()
    const { before, after } = this.#steps.find((step) => step.id === id)!
    const next = revert(before, after, current)
    if (!same(next, current)) restore(next)
    this.#steps = this.#steps.filter((step) => step.id !== id)
    return !same(next, current)
  }

  undoLast(current: T, restore: (next: T) => void): 'done' | 'nothing' {
    let failure: unknown = null
    for (const step of this.#steps.toReversed()) {
      try {
        if (this.undo(step.id, current, restore)) return 'done'
      } catch (error) {
        failure ??= error
        if (step.refused) continue
        step.refused = true
        throw error
      }
    }
    if (failure) throw failure
    return 'nothing'
  }
}
