/** 內建的排法：先跑共同的規則，再檢查各自的特色。 */
import { describe, expect, test } from 'vitest'
import type { Direction, Group, Input, OptionValue, Sizes } from '../../ui/layout-plugins/api.ts'
import { CHECKS } from '../../ui/layout-plugins/conformance.ts'
import layouts from './arranged.ts'
import { flow } from './flow/index.ts'

describe.each(layouts.map((layout) => [layout.id, layout] as const))('排法 %s', (_, layout) => {
  // 可以自由移動的排法要執行好幾萬次動作，電腦忙碌時會超過預設的 5 秒
  test.each(CHECKS)('$name', ({ run }) => expect(run(layout)).toEqual([]), 30_000)
})

const sizes = (min: number, natural: [number, number], max: [number, number]): Sizes => ({
  min: { width: min, height: 50 },
  natural: { width: natural[0], height: natural[1] },
  snug: natural[0],
  max: { width: max[0], height: max[1] },
})

/** 直向寬 `width`、縮窄後 `snug`、最矮 200，橫向寬 340、高 `height`。 */
const group = (id: string, { width = 200, snug = width, height = 200, least = 200 }: { width?: number; snug?: number; height?: number; least?: number } = {}): Group => ({
  id,
  folded: false,
  foldable: true,
  shown: [],
  faders: [],
  forms: {
    strips: { min: { width: 100, height: least }, natural: { width, height: 300 }, snug, max: { width: 100_000, height: 560 } },
    rows: sizes(150, [340, height], [100_000, height * 1.5]),
  },
  data: null,
})

const wide = (...widths: number[]) => widths.map((width, index) => group(`g${index}`, { width }))
const tall = (...heights: number[]) => heights.map((height, index) => group(`g${index}`, { height }))

interface Wanted {
  direction?: Direction
  /** 看得到的區域。 */
  area?: Input['area']
  options?: Record<string, OptionValue>
}

/** 每個群組的 [x, y, 寬, 高]。 */
function places(groups: Group[], { direction = 'vertical', area = { width: 700, height: 650 }, options }: Wanted = {}) {
  const defaults = Object.fromEntries(flow.options!.map((option) => [option.id, option.default]))
  const { boxes } = flow.arrange({ area, gap: 10, groups, shared: null, pads: null, options: { ...defaults, direction, ...options } })
  return groups.map(({ id }) => {
    const { x, y, width, height } = boxes[id]
    return [x, y, width, height]
  })
}

const columnsOf = (all: number[][]) => all.map(([x, y, width]) => [x, y, width])

describe('依序排列直向', () => {
  test('自動_放得下就並排，寬度依需要的比例分完，全部放得下時拉高到填滿', () => {
    expect(places(wide(300, 200))).toEqual([
      [0, 0, 414, 560],
      [424, 0, 276, 560],
    ])
    expect(places(wide(200), { area: { width: 700, height: 400 } })).toEqual([[0, 0, 700, 400]])
  })

  test('自動_需要兩列時，每一列盡量一樣滿', () => {
    // 照順序填滿是 3 + 1，改成 2 + 2 每一列比較平均
    expect(columnsOf(places(wide(200, 200, 200, 200)))).toEqual([
      [0, 0, 345],
      [355, 0, 345],
      [0, 330, 345],
      [355, 330, 345],
    ])
  })

  test('縮窄能少一列_才縮窄，每個從看得清楚的寬度往通常的分到一樣的比例', () => {
    const both = (widths: [number, number][], area?: Input['area'], columns = 'auto') =>
      columnsOf(places(widths.map(([width, snug], index) => group(`g${index}`, { width, snug })), { area, options: { columns } }))
    // 扣掉間距有 690：通常要 720，縮窄後最少 590，所以兩個都分到差距的 100 / 130
    expect(both([[410, 290], [310, 300]])).toEqual([[0, 0, 382], [392, 0, 308]])
    // 縮窄也放不下，和不能縮窄時相同
    expect(both([[600, 430], [400, 285]])).toEqual([[0, 0, 700], [0, 330, 700]])
    // 三列變成兩列：只有放不下的那一列縮窄
    expect(both([[400, 300], [400, 300], [400, 300]])).toEqual([[0, 0, 345], [355, 0, 345], [0, 330, 700]])
    // 使用者指定了數量時照指定的，寬度依需要的比例
    expect(both([[410, 290], [310, 300]], undefined, '2')).toEqual([[0, 0, 392], [402, 0, 298]])
  })

  test('每列兩個_後面的往下排，最後一列只有一個時用滿寬度', () => {
    expect(columnsOf(places(wide(200, 200, 200), { options: { columns: '2' } }))).toEqual([
      [0, 0, 345],
      [355, 0, 345],
      [0, 330, 700],
    ])
  })

  test('每列四個但放不下_減少到放得下', () => {
    // 每個最窄 100：三個要 320，四個要 430
    const area = { width: 400, height: 650 }
    expect(columnsOf(places(wide(200, 200, 200, 200), { area, options: { columns: '4' } })).map(([, , width]) => width)).toEqual([126, 126, 128, 400])
  })

  test('比區域還寬的群組_獨佔一列並縮到放得下', () => {
    expect(columnsOf(places(wide(900, 200)))).toEqual([
      [0, 0, 700],
      [0, 330, 700],
    ])
  })

  test('放不下時_用最矮的高度往下捲動，底部剛好在兩列之間就拉高到看得出下面還有', () => {
    const rows = (height: number) =>
      places(wide(600, 600, 600), { area: { width: 700, height } }).map(([, y, , tall]) => [y, tall])
    // 第二列本來就只看得到一部分
    expect(rows(300)).toEqual([[0, 200], [210, 200], [420, 200]])
    // 第二列剛好完整：拉高後被切掉 42
    expect(rows(410)).toEqual([[0, 221], [231, 221], [462, 200]])
  })

  test('使用者固定推桿高度_每一列都一樣高，不拉高也不縮短', () => {
    expect(places(wide(600, 600), { options: { verticalHeight: 200 } }).map(([, , , height]) => height)).toEqual([300, 300])
  })
})

describe('依序排列橫向', () => {
  const horizontal = (groups: Group[], change: Wanted = {}) => places(groups, { direction: 'horizontal', ...change })

  test('自動_放得下幾欄就幾欄，每個一樣寬，後面的放到最短的一欄', () => {
    // 700 放得下兩個 340；左欄放得下時拉高到填滿，最多 1.5 倍
    expect(horizontal(tall(400, 100, 100), { area: { width: 700, height: 400 } })).toEqual([
      [0, 0, 345, 400],
      [355, 0, 345, 150],
      [355, 160, 345, 150],
    ])
  })

  test('每列一個_用滿寬度', () => {
    expect(horizontal(tall(200, 200), { area: { width: 700, height: 300 }, options: { columns: '1' } })).toEqual([
      [0, 0, 700, 200],
      [0, 210, 700, 200],
    ])
  })

  test('每列四個但放不下_減少到放得下', () => {
    const area = { width: 480, height: 200 }
    expect(columnsOf(horizontal(tall(200, 200, 200, 200), { area, options: { columns: '4' } })).map(([x]) => x)).toEqual([0, 163, 326, 0])
  })

  test('比一欄需要的還窄_仍放一欄', () => {
    expect(horizontal(tall(200), { area: { width: 300, height: 200 } })).toEqual([[0, 0, 300, 200]])
  })

  test('使用者固定推桿高度_不拉高', () => {
    expect(horizontal(tall(100), { options: { horizontalHeight: 60 } })).toEqual([[0, 0, 700, 100]])
  })
})
