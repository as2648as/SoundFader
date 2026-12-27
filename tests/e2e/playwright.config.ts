import { defineConfig } from '@playwright/test'
import { edge } from './browser.ts'

export default defineConfig({
  testDir: '.',
  globalSetup: './global-setup.ts',
  outputDir: '../../target/e2e',
  fullyParallel: true,
  // 每個 worker 各開一個瀏覽器；太多時，電腦忙碌會讓瀏覽器來不及開啟
  workers: 4,
  forbidOnly: true,
  reporter: [['list']],
  // 基準圖由模擬頁產生，不是由目前的畫面產生，見 capture-mockup.ts
  snapshotPathTemplate: '{testDir}/mockup/{arg}{ext}',
  updateSnapshots: 'none',
  use: {
    locale: 'zh-TW',
    timezoneId: 'Asia/Taipei',
    headless: true,
    launchOptions: edge(),
  },
})
