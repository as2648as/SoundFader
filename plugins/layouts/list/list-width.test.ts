import { describe, expect, test } from 'vitest'
import { listWidth, stepListWidth } from './list-width.ts'

describe('清單寬度', () => {
  test.each([
    ['放得下_照設定', 190, 1200, 190],
    ['設定超過上限_停在 320', 400, 1200, 320],
    ['超過面板的四成_縮到四成', 300, 620, 248],
    ['窄到放不下名稱_只留圖示', 109, 1200, 64],
    ['剛好放得下名稱_照設定', 110, 1200, 110],
    ['內容區剛好剩 360_照設定', 190, 550, 190],
    ['內容區剩不到 360_只留圖示', 190, 549, 64],
  ])('%s', (_name, wanted, panelWidth, expected) => {
    expect(listWidth(wanted, panelWidth)).toBe(expected)
  })

  test.each([
    ['加寬_多 10', 190, 10, 200],
    ['只留圖示時加寬_直接回到放得下名稱', 64, 10, 110],
    ['縮到放不下名稱_直接只留圖示', 110, -10, 64],
    ['已經最窄再縮_不變', 64, -10, 64],
    ['已經最寬再加_不變', 320, 10, 320],
  ])('用鍵盤%s', (_name, width, by, expected) => {
    expect(stepListWidth(width, by)).toBe(expected)
  })
})
