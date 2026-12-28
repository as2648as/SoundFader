import { afterEach, expect, test } from 'vitest'
import { en } from './en.ts'
import { ja } from './ja.ts'
import { locale, systemLocale, t } from './index.svelte.ts'
import { zhCN } from './zh-CN.ts'
import { settingsZhTW } from './settings/zh-TW.ts'
import { zhTW } from './zh-TW.ts'

const LANGUAGES = { 'zh-TW': zhTW, 'zh-CN': zhCN, ja, en }
const placeholders = (text: string) => [...text.matchAll(/\{\w+\}/g)].map(([name]) => name).sort()

afterEach(() => {
  locale.current = 'en'
})

test.each(Object.entries(LANGUAGES))('語言檔 %s_文字齊全且參數和繁體中文相同', (_name, messages: Record<string, string>) => {
  expect(Object.keys(messages).sort()).toEqual(Object.keys(zhTW).sort())
  for (const [key, text] of Object.entries(messages)) {
    expect(text.trim(), key).not.toBe('')
    expect(placeholders(text), key).toEqual(placeholders(zhTW[key as keyof typeof zhTW]))
  }
})

test('設定頁的文字_沒有被其他畫面的同名文字蓋掉', () => {
  expect(zhTW).toMatchObject(settingsZhTW)
})

test('切換語言_顯示該語言並代入參數', () => {
  locale.current = 'ja'
  expect(t('connected', { name: 'Demo' })).toBe('Demo 接続済み')
})

test.each([
  [['zh-TW'], 'zh-TW'],
  [['zh-Hant-HK'], 'zh-TW'],
  [['zh-CN'], 'zh-CN'],
  [['zh-Hans'], 'zh-CN'],
  [['fr', 'ja-JP'], 'ja'],
  [['fr'], 'en'],
])('系統語言 %s_使用 %s', (languages, expected) => {
  expect(systemLocale(languages)).toBe(expected)
})
