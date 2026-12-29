import type { Page } from '@playwright/test'
import { pathToFileURL } from 'node:url'
import { PREVIEW_FILE } from '../../scripts/build-preview.ts'
import type { StillLevels } from '../../ui/state/fake/core.ts'

/** 訊息顯示的時間固定，截圖才會相同。 */
export const NOW = new Date('2026-12-28T10:30:00+08:00')

/** 兩邊都關閉動畫，靜音鈕的明暗才不會停在不同階段。 */
export const PAGE = { locale: 'zh-TW', timezoneId: 'Asia/Taipei', reducedMotion: 'reduce' } as const

export const screenshotOptions = { animations: 'disabled', caret: 'hide', scale: 'css' } as const

declare global {
  interface Window {
    /** 等教學出現，再按幾次「下一步」。 */
    tourStep: (presses: number) => Promise<void>
  }
}

/** 開啟只有介面的預覽頁，並等到畫面出現。 */
export async function openPanel(page: Page, levels: StillLevels = {}) {
  await page.addInitScript(() => {
    window.tourStep = async (presses) => {
      // 位置在下一次繪製時才量得到
      const painted = async () => {
        for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame)
      }
      await painted()
      for (; presses > 0; presses--) {
        document.querySelector<HTMLElement>('[data-tour-step] .primary')!.click()
        await painted()
      }
      // 焦點會自動回到「下一步」；截圖時模擬頁沒有焦點框
      document.querySelector<HTMLElement>('[data-tour-step] .primary')!.style.outline = 'none'
    }
  })
  await page.addInitScript((still) => (window.stillLevels = still), levels)
  await page.goto(`${pathToFileURL(PREVIEW_FILE)}?bare`)
  await page.locator('[data-channel]').first().waitFor()
}
