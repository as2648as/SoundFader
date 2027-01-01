import { en } from './en.ts'
import { ja } from './ja.ts'
import { zhCN } from './zh-CN.ts'
import { zhTW } from './zh-TW.ts'

export type MessageKey = keyof typeof zhTW
/** 其他語言少一句就無法通過型別檢查。 */
export type Messages = Record<MessageKey, string>

export const LOCALES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const
export type Locale = (typeof LOCALES)[number]

const MESSAGES: Record<Locale, Messages> = { 'zh-TW': zhTW, 'zh-CN': zhCN, ja, en }

let current = $state<Locale>('en')

export const locale = {
  get current() {
    return current
  },
  set current(value: Locale) {
    current = value
  },
}

/** 寫在 `lang` 的代號，字型才會選對。 */
export const languageTag = () => ({ 'zh-TW': 'zh-Hant', 'zh-CN': 'zh-Hans', ja: 'ja', en: 'en' })[current]

type Args = Record<string, string | number>

/** 代入 {名稱}；沒有提供的參數保留原樣，才看得出漏了什麼。 */
export function fill(text: string, args: Args = {}): string {
  return text.replace(/\{(\w+)\}/g, (whole, name) => String(args[name] ?? whole))
}

export const t = (key: MessageKey, args?: Args): string => fill(MESSAGES[current][key], args)

export const isMessageKey = (key: string): key is MessageKey => Object.hasOwn(zhTW, key)

/** 依使用者偏好的順序找第一個支援的語言，都沒有時用英文。 */
export function systemLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    if (/^zh\b/i.test(language)) return /hans|cn|sg/i.test(language) ? 'zh-CN' : 'zh-TW'
    if (/^ja\b/i.test(language)) return 'ja'
    if (/^en\b/i.test(language)) return 'en'
  }
  return 'en'
}
