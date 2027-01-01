/** 背景透出來時，由外到內各層的底色。範圍和核心檢查的相同，顏色在 ui/styles/tokens.css。 */
export const LAYER_RANGE = { min: -60, max: 12 } as const

/** 每一層的預設值，以及使用它的 CSS 變數。 */
export const LAYERS = {
  content: { usual: -25, variable: '--content' },
  card: { usual: -25, variable: '--panel' },
  button: { usual: -35, variable: '--raise' },
} as const

export type Layer = keyof typeof LAYERS

export const LAYER_NAMES = Object.keys(LAYERS) as Layer[]

/** 負數疊那一層的深色，正數疊共用的亮色，數值是不透明度的百分比。 */
export const layerColor = (layer: Layer, value: number) =>
  `rgb(var(${value < 0 ? `--dark-${layer}` : '--light'}) / ${Math.abs(value) / 100})`
