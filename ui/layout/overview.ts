export const HEIGHT_RANGE = { vertical: [80, 600], horizontal: [46, 110] } as const

/** 單一輸出橫向：把剩下的空間平均分給每一列，但有上限。 */
export const extraRowHeight = (freeHeight: number, rows: number): number =>
  rows === 0 ? 0 : Math.max(0, Math.min(28, Math.floor(freeHeight / rows)))
