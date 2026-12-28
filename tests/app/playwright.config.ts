import { defineConfig } from '@playwright/test'

/** 執行 target/release 的正式版，先用 `pnpm build` 建置。 */
export default defineConfig({
  testDir: '.',
  outputDir: '../../target/app-tests/results',
  // 每個測試都開一個程式，同時開太多時 WebView2 會來不及開啟
  workers: 1,
  timeout: 60_000,
  forbidOnly: true,
  reporter: [['list']],
})
