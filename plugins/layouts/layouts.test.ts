/** 內建的排法：先跑共同的規則，再檢查各自的特色。 */
import { describe, expect, test } from 'vitest'
import type { Group, Input, LayoutPlugin, OptionValue, Sizes } from '../../ui/layout-plugins/api.ts'
import { CHECKS } from '../../ui/layout-plugins/conformance.ts'
import layouts from './layouts.ts'
import { fill } from './fill/index.ts'
import { pack } from './pack/index.ts'
import { side } from './side/index.ts'

describe.each(layouts.map((layout) => [layout.id, layout] as const))('排法 %s', (_, layout) => {
  // 可以自由移動的排法要執行好幾萬次動作，電腦忙碌時會超過預設的 5 秒
  test.each(CHECKS)('$name', ({ run }) => expect(run(layout)).toEqual([]), 30_000)
})

const sizes = (min: number, natural: [number, number], max: [number, number]): Sizes => ({
  min: { width: min, height: 50 },
  natural: { width: natural[0], height: natural[1] },
  max: { width: max[0], height: max[1] },
})

/** 直向寬 `width`，橫向高 `height`。 */
const group = (id: string, { width = 200, height = 200, folded = false } = {}): Group => ({
  id,
  folded,
  shown: [],
  faders: Array.from({ length: Math.round((height - 58) / 46) }, (_, index) => ({
    id: `${id}-${index}`,
    master: index === 0,
    muted: false,
    soloed: false,
    idle: false,
    missing: false,
  })),
  forms: {
    strips: sizes(100, [width, 300], [width * 1.45, 560]),
    rows: sizes(150, [340, height], [560, 900]),
    ...(folded && { line: sizes(200, [230, 80], [560, 80]) }),
  },
  data: null,
})

function arrange(plugin: LayoutPlugin, groups: Group[], change: Partial<Input> = {}) {
  const defaults = Object.fromEntries((plugin.options ?? []).map((option) => [option.key, option.default]))
  const input = { area: { width: 700, height: 650 }, gap: 10, direction: 'vertical' as const, fixedHeight: false, groups, shared: null, ...change }
  return plugin.arrange({ ...input, options: { ...defaults, ...change.options } })
}

function places(plugin: LayoutPlugin, groups: Group[], change: Partial<Input> = {}) {
  const { boxes } = arrange(plugin, groups, change)
  return groups.map(({ id }) => {
    const { x, y, width, height } = boxes[id]
    return [x, y, width, height]
  })
}
const wide = (...widths: number[]) => widths.map((width, index) => group(`g${index}`, { width }))
const tall = (...heights: number[]) => heights.map((height, index) => group(`g${index}`, { height }))

test('靠左貼齊直向_維持內容的大小並換行，對齊時整列一起移動', () => {
  const groups = wide(300, 200, 300)
  expect(places(pack, groups)).toEqual([
    [0, 0, 300, 300],
    [310, 0, 200, 300],
    [0, 310, 300, 300],
  ])
  const starts = (align: OptionValue) => places(pack, groups, { options: { align } }).map(([x]) => x)
  expect(starts('center')).toEqual([95, 405, 200])
  expect(starts('right')).toEqual([190, 500, 400])
})

test('靠左貼齊橫向_放滿看得到的高度才換欄', () => {
  const area = { width: 700, height: 420 }
  expect(places(pack, tall(200, 200, 150), { direction: 'horizontal', area })).toEqual([
    [0, 0, 340, 200],
    [350, 0, 340, 200],
    [0, 210, 340, 150],
  ])
})

test('靠左貼齊每列兩組_同一欄對齊，放不下時寬的先縮，再窄就減少組數', () => {
  const options = { columns: '2' }
  expect(places(pack, wide(300, 200, 200), { options })).toEqual([
    [0, 0, 300, 300],
    [310, 0, 200, 300],
    [0, 310, 200, 300],
  ])
  const at = (width: number) => places(pack, wide(600, 200), { options, area: { width, height: 650 } }).map(([x, y, w]) => [x, y, w])
  expect(at(510)).toEqual([[0, 0, 300], [310, 0, 200]])
  expect(at(200)).toEqual([[0, 0, 200], [0, 310, 200]])
})

test('靠左貼齊橫向每列兩組_平分寬度，後面的補到最短的一欄', () => {
  expect(places(pack, tall(200, 100, 150), { direction: 'horizontal', options: { columns: '2' } })).toEqual([
    [0, 0, 345, 200],
    [355, 0, 345, 100],
    [355, 110, 345, 150],
  ])
})

test('橫向三種主畫面_依最短欄放置，等高時先放左邊', () => {
  const groups = tall(200, 200, 200)
  const area = { width: 700, height: 420 }
  const positions = (plugin: LayoutPlugin, options: Record<string, OptionValue> = {}) =>
    places(plugin, groups, { direction: 'horizontal', area, options }).map(([x, y]) => [x, y])

  expect(positions(pack)).toEqual([[0, 0], [350, 0], [0, 210]])
  expect(positions(pack, { columns: '2' })).toEqual([[0, 0], [355, 0], [0, 210]])
  expect(positions(fill)).toEqual([[0, 0], [355, 0], [0, 214]])
  expect(positions(side)).toEqual(positions(fill))
})

test('橫向填滿_放大群組後欄位不變', () => {
  const groups = tall(200, 200, 200, 200)
  ;[300, 100, 300, 100].forEach((height, index) => {
    groups[index].forms.rows!.natural.height = height
  })
  const positions = places(fill, groups, {
    direction: 'horizontal',
    area: { width: 700, height: 650 },
  })
  expect(positions.map(([x]) => x)).toEqual([0, 355, 355, 0])
})

test('填滿空間直向_同樣的比例加寬並拉高，都有上限', () => {
  // (700 - 10) / 500 = 1.38 倍
  expect(places(fill, wide(300, 200))).toEqual([
    [0, 0, 414, 560],
    [424, 0, 276, 560],
  ])
  expect(places(fill, wide(200))).toEqual([[0, 0, 290, 560]])
  expect(places(fill, wide(200), { fixedHeight: true })).toEqual([[0, 0, 290, 300]])
})

test('填滿空間橫向_欄數依內容決定，展開的最多拉高 1.35 倍', () => {
  const area = { width: 1000, height: 600 }
  expect(places(fill, tall(242, 104, 104), { direction: 'horizontal', area })).toEqual([
    [0, 0, 495, 326],
    [505, 0, 495, 140],
    [505, 150, 495, 140],
  ])
})

test('收合側欄_折疊的在側邊一欄，其他的填滿旁邊；側欄可以放在右邊', () => {
  const groups = [group('a', { folded: true }), group('b', { width: 400 }), group('c', { folded: true })]
  expect(places(side, groups)).toEqual([
    [0, 0, 230, 80],
    [240, 0, 460, 560],
    [0, 90, 230, 80],
  ])
  expect(places(side, groups, { options: { side: 'right' } }).map(([x]) => x)).toEqual([470, 0, 470])
})

test('收合側欄視窗太窄_折疊的改放在上面', () => {
  const groups = [group('a', { folded: true }), group('b', { width: 400 }), group('c', { folded: true })]
  const area = { width: 500, height: 650 }
  expect(places(side, groups, { area }).map(([x, y, width]) => [x, y, width])).toEqual([
    [0, 0, 245],
    [0, 90, 500],
    [255, 0, 245],
  ])
})
test('收合側欄_全部群組折疊時填滿可用空間', () => {
  const groups = [group('a', { folded: true }), group('b', { folded: true }), group('c', { folded: true })]
  expect(places(side, groups)).toEqual(places(fill, groups))
})

test('填滿空間直向_每列獨立放大，達上限後靠左', () => {
  const positions = places(fill, wide(300, 200, 100, 300, 100), { area: { width: 700, height: 650 } })
  expect(positions.map(([x, y, width]) => [x, y, width])).toEqual([
    [0, 0, 340],
    [350, 0, 226],
    [586, 0, 113],
    [0, 330, 435],
    [445, 330, 145],
  ])
})

test('填滿空間直向_兩列剛好放下時高度完整', () => {
  const groups = wide(300, 300, 300, 300)
  const area = { width: 700, height: 110 }
  const result = arrange(fill, groups, { area })
  expect(places(fill, groups, { area })).toEqual([
    [0, 0, 345, 50],
    [355, 0, 345, 50],
    [0, 60, 345, 50],
    [355, 60, 345, 50],
  ])
  expect(result.height).toBe(110)
})

test('填滿空間直向_放不下所有列才捲動，畫面內的列完整', () => {
  const groups = wide(300, 300, 300, 300, 300, 300)
  const area = { width: 700, height: 110 }
  const result = arrange(fill, groups, { area })
  expect(places(fill, groups, { area })).toEqual([
    [0, 0, 345, 50],
    [355, 0, 345, 50],
    [0, 60, 345, 50],
    [355, 60, 345, 50],
    [0, 120, 345, 50],
    [355, 120, 345, 50],
  ])
  expect(result.height).toBe(170)
})

test('填滿空間直向_固定高度仍保留原本列高', () => {
  const groups = wide(300, 300, 300, 300)
  const change = { area: { width: 700, height: 110 }, fixedHeight: true }
  const result = arrange(fill, groups, change)
  expect(places(fill, groups, change)).toEqual([
    [0, 0, 345, 300],
    [355, 0, 345, 300],
    [0, 310, 345, 300],
    [355, 310, 345, 300],
  ])
  expect(result.height).toBe(610)
})

test('填滿空間直向_不同最小列高仍可完整放下兩列', () => {
  const groups = wide(300, 300, 300, 300)
  groups[0].forms.strips!.min.height = 100
  const area = { width: 700, height: 160 }
  const result = arrange(fill, groups, { area })
  expect(places(fill, groups, { area })).toEqual([
    [0, 0, 345, 100],
    [355, 0, 345, 100],
    [0, 110, 345, 50],
    [355, 110, 345, 50],
  ])
  expect(result.height).toBe(160)
})

test('填滿空間直向_列高不超過群組上限', () => {
  const groups = wide(300, 300, 300, 300)
  const area = { width: 700, height: 2000 }
  const result = arrange(fill, groups, { area })
  expect(places(fill, groups, { area }).map(([, , , height]) => height)).toEqual([560, 560, 560, 560])
  expect(result.height).toBe(1130)
})
