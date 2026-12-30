/** 各聲道分開時要畫哪些聲道；單聲道也畫左右兩條。 */
export const lanes = (count: number): number[] => Array.from({ length: Math.max(2, count) }, (_, index) => index)
