/** 各聲道分開時，每一條的寬度與間隔不能小於這個值 (px)，否則分不出是哪一條。 */
const MIN_LANE = 2
const GAP = 1

/** 多聲道的音量表要多寬才畫得下。 */
export const lanesWidth = (count: number) => count * (MIN_LANE + GAP) - GAP
