import { buildPreview, buildStyleCheck } from '../../scripts/build-preview.ts'
import { ON_GITHUB } from './browser.ts'

export default async () => {
  console.log(ON_GITHUB ? '在 GitHub 執行，略過和模擬頁的截圖比對' : '包含和模擬頁的截圖比對')
  await buildPreview()
  await buildStyleCheck()
}
