/** 一組按鍵的讀取與顯示。記錄的是位置，寫法見 crates/sf-core/src/shortcut.rs。 */
import { isMessageKey, t } from '../i18n/index.svelte.ts'

/** 從事件讀取需要的部分；放開組合鍵的事件也用它判斷。 */
export type KeyState = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>

/** 依序是寫法與事件的欄位。 */
const MODIFIERS = [
  ['Ctrl', 'ctrlKey'],
  ['Alt', 'altKey'],
  ['Shift', 'shiftKey'],
  ['Win', 'metaKey'],
] as const

/** 單獨按下時不是一組按鍵。`code` 是空的代表不知道是哪個鍵。 */
const NOT_KEYS = /^$|^(Control|Alt|Shift|Meta)(Left|Right)$/

/** 事件發生時按著的組合鍵，沒有時是空字串。 */
export const heldOf = (event: KeyState): string =>
  MODIFIERS.filter(([, field]) => event[field]).map(([name]) => name).join('+')

/** 事件按下的是哪一組；只按組合鍵時是 null。 */
export function keysOf(event: KeyState): string | null {
  if (NOT_KEYS.test(event.code)) return null
  const held = heldOf(event)
  return held ? `${held}+${event.code}` : event.code
}

/** 收到 `event` 之後，這一組是否還按著；放開其中任何一個就不算。 */
export function isHeld(keys: string, event: KeyState & { type: string }): boolean {
  const parts = keys.split('+')
  if (event.type === 'keyup' && event.code === parts.at(-1)) return false
  return MODIFIERS.every(([name, field]) => event[field] || !parts.includes(name))
}

/** 目前的鍵盤配置：位置 → 印在鍵帽上的字。 */
export type KeyboardLayout = Pick<ReadonlyMap<string, string>, 'get'>

/** 不受鍵盤配置影響，或拿不到配置時的名稱。 */
const NAMES: Record<string, string> = {
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Escape: 'Esc',
  PageUp: 'Page Up',
  PageDown: 'Page Down',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Backquote: '`',
  Comma: ',',
  Period: '.',
  Slash: '/',
}

const NUMPAD: Record<string, string> = { Add: '+', Subtract: '-', Multiply: '*', Divide: '/', Decimal: '.' }

function nameOf(code: string, layout: KeyboardLayout | null): string {
  if (code.startsWith('Numpad')) {
    const key = code.slice('Numpad'.length)
    return t('key.numpad', { key: NUMPAD[key] ?? key })
  }
  const translated = `key.${code}`
  if (isMessageKey(translated)) return t(translated)
  return layout?.get(code)?.toUpperCase() ?? NAMES[code] ?? code.replace(/^(Key|Digit)(?=.$)/, '')
}

/** 顯示給使用者看的寫法，例如 `Ctrl+Z`。 */
export function labelOf(keys: string, layout: KeyboardLayout | null): string {
  const parts = keys.split('+')
  return [...parts.slice(0, -1), nameOf(parts.at(-1)!, layout)].join('+')
}

/** 會打字的欄位，文字與復原都由它自己處理。 */
export const isTyping = (target: EventTarget | null): boolean =>
  target instanceof HTMLElement &&
  target.matches('textarea, [contenteditable], input:not([type=range], [type=checkbox], [type=radio], [type=color], [type=button])')

/** 焦點在這裡時，不加組合鍵的按鍵用來輸入或選擇項目。 */
export const takesKey = (target: EventTarget | null, keys: string): boolean =>
  isTyping(target) || (target instanceof HTMLSelectElement && /^(Shift\+)?\w+$/.test(keys))
