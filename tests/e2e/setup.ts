import type { Page } from '@playwright/test'
import { pathToFileURL } from 'node:url'
import { PREVIEW_FILE } from '../../scripts/build-preview.ts'
import type { StillLevels } from '../../ui/state/fake/core.ts'

/** 訊息顯示的時間固定，截圖才會相同。 */
export const NOW = new Date('2026-12-28T10:30:00+08:00')

/** 兩邊都關閉動畫，靜音鈕的明暗才不會停在不同階段。 */
export const PAGE = { locale: 'zh-TW', timezoneId: 'Asia/Taipei', reducedMotion: 'reduce' } as const

export const screenshotOptions = { animations: 'disabled', caret: 'hide', scale: 'css' } as const

/** 開啟只有介面的預覽頁，並等到畫面出現。 */
export async function openPanel(page: Page, levels: StillLevels = {}) {
  await page.addInitScript((still) => (window.stillLevels = still), levels)
  await page.goto(`${pathToFileURL(PREVIEW_FILE)}?bare`)
  await page.locator('[data-channel]').first().waitFor()
}
