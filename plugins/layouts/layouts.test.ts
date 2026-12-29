/** 內建的排法：先跑共同的規則，再檢查各自的特色。 */
import { describe, expect, test } from 'vitest'
import type { Direction, Group, Input, LayoutPlugin, OptionValue, Sizes } from '../../ui/layout-plugins/api.ts'
import { CHECKS } from '../../ui/layout-plugins/conformance.ts'
import layouts from './arranged.ts'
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

const LINE = sizes(200, [230, 80], [560, 80])

/** 直向寬 `width`，橫向高 `height`。 */
const group = (id: string, { width = 200, height = 200, folded = false } = {}): Group => ({
  id,
  folded,
  foldable: true,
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
    ...(folded && { line: LINE }),
  },
  ...(!folded && { foldedForms: { line: LINE } }),
  data: null,
})

/** 沒有寫的方向是直向；推桿高度是選項，這裡只分成自動與固定。 */
type Wanted = Partial<Input> & { direction?: Direction; fixedHeight?: boolean }

function arrange(plugin: LayoutPlugin, groups: Group[], { direction = 'vertical', fixedHeight = false, options, ...change }: Wanted = {}) {
  const defaults = Object.fromEntries((plugin.options ?? []).map((option) => [option.key, option.default]))
  const chosen = { ...defaults, direction, ...(fixedHeight && { [`${direction}Height`]: 100 }), ...options }
  return plugin.arrange({ area: { width: 700, height: 650 }, gap: 10, groups, shared: null, pads: null, ...change, options: chosen })
}

function places(plugin: LayoutPlugin, groups: Group[], change: Wanted = {}) {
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

test('靠左貼齊橫向_依順序由上往下排成一欄，視窗再寬或超過看得到的高度也不換欄', () => {
  const area = { width: 1600, height: 420 }
  const change = { direction: 'horizontal' as const, area }
  expect(places(pack, tall(200, 150), change)).toEqual([
    [0, 0, 340, 200],
    [0, 210, 340, 150],
  ])
  // 收合的和展開的混在一起
  const groups = [group('a'), group('b', { height: 80, folded: true }), group('c', { height: 150 }), group('d', { height: 80, folded: true })]
  expect(places(pack, groups, change)).toEqual([
    [0, 0, 340, 200],
    [0, 210, 340, 80],
    [0, 300, 340, 150],
    [0, 460, 340, 80],
  ])
  expect(arrange(pack, groups, change).height).toBe(540)
})

test('靠左貼齊橫向_整欄依對齊移動，視窗較窄時縮到放得下', () => {
  const at = (align: OptionValue, width: number) =>
    places(pack, tall(200, 150), { direction: 'horizontal', area: { width, height: 420 }, options: { align } }).map(([x, , wide]) => [x, wide])
  expect(at('left', 700)).toEqual([[0, 340], [0, 340]])
  expect(at('center', 700)).toEqual([[180, 340], [180, 340]])
  expect(at('right', 700)).toEqual([[360, 340], [360, 340]])
  for (const align of ['left', 'center', 'right']) expect(at(align, 300)).toEqual([[0, 300], [0, 300]])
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

test('靠左貼齊橫向指定組數_一組時放大到上限，三組與四組時平分寬度', () => {
  const at = (columns: string) => places(pack, tall(200, 100, 150, 120, 80), { direction: 'horizontal', options: { columns } })
  expect(at('1')).toEqual([
    [0, 0, 560, 200],
    [0, 210, 560, 100],
    [0, 320, 560, 150],
    [0, 480, 560, 120],
    [0, 610, 560, 80],
  ])
  expect(at('3')).toEqual([
    [0, 0, 226, 200],
    [236, 0, 226, 100],
    [472, 0, 226, 150],
    [236, 110, 226, 120],
    [472, 160, 226, 80],
  ])
  expect(at('4')).toEqual([
    [0, 0, 167, 200],
    [177, 0, 167, 100],
    [354, 0, 167, 150],
    [531, 0, 167, 120],
    [177, 110, 167, 80],
  ])
})

test('橫向三種主畫面_依最短欄放置，等高時先放左邊', () => {
  const groups = tall(200, 200, 200)
  const area = { width: 700, height: 420 }
  const positions = (plugin: LayoutPlugin, options: Record<string, OptionValue> = {}) =>
    places(plugin, groups, { direction: 'horizontal', area, options }).map(([x, y]) => [x, y])

  expect(positions(pack)).toEqual([[0, 0], [0, 210], [0, 420]])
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

test('收合側欄打開「全部收合時填滿空間」_全部折疊才填滿，展開任何一組就回到側欄', () => {
  const options = { fillWhenFolded: true }
  const groups = [shut('a'), shut('b'), shut('c')]
  for (const value of ['left', 'right']) {
    for (const direction of ['vertical', 'horizontal'] as const) {
      const change = { direction, options: { ...options, side: value } }
      expect(arrange(side, groups, change)).toEqual(arrange(fill, groups, { direction }))
      const some = [shut('a'), group('b'), shut('c')]
      expect(arrange(side, some, change)).toEqual(arrange(side, some, { direction, options: { side: value } }))
    }
  }
})

const shut = (id: string, line = 80) => {
  const one = group(id, { folded: true })
  one.forms.line = sizes(200, [230, line], [560, line])
  one.forms.line.min.height = line
  return one
}

test('收合側欄展開時保留在側欄_側欄一直列出全部群組，位置不因展開而改變，展開的另外放在旁邊', () => {
  const keep = (value: string, width = 700) => ({ area: { width, height: 650 }, options: { keepOpen: true, side: value } })
  const all = [shut('a'), shut('b'), shut('c')]
  const some = [shut('a'), group('b', { width: 400 }), shut('c')]
  for (const [value, x, rest] of [['left', 0, 240], ['right', 470, 0]] as const) {
    const listed = arrange(side, all, keep(value)).boxes
    expect(Object.values(listed).map((box) => [box.x, box.y])).toEqual([[x, 0], [x, 90], [x, 180]])
    const { boxes, copies, ...others } = arrange(side, some, keep(value))
    expect({ a: boxes.a, ...copies, c: boxes.c }).toEqual(listed)
    expect(boxes.b).toEqual({ x: rest, y: 0, width: 460, height: 560, form: 'strips' })
    expect(others).toEqual({ height: 560 })
  }
  // 視窗太窄時側欄在上面，一列兩組
  const listed = arrange(side, all, keep('right', 500)).boxes
  const { boxes, copies } = arrange(side, some, keep('right', 500))
  expect({ a: boxes.a, ...copies, c: boxes.c }).toEqual(listed)
  expect(boxes.b).toMatchObject({ x: 0, y: 180, width: 500 })
})

test('收合側欄保留展開的群組又打開全部收合時填滿_全部收合才填滿，全部展開也留著側欄', () => {
  const options = { keepOpen: true, fillWhenFolded: true }
  const all = [shut('a'), shut('b')]
  expect(arrange(side, all, { options })).toEqual(arrange(fill, all))
  const { boxes, copies } = arrange(side, [group('a'), group('b')], { options })
  expect(Object.values(copies!).map(({ x, y }) => [x, y])).toEqual([[0, 0], [0, 90]])
  expect(boxes.a.x).toBe(240)
})

test('收合側欄全部折疊_仍在側欄排成一欄，其餘空間說明點哪一側展開', () => {
  const groups = [shut('a'), shut('b'), shut('c')]
  const left = arrange(side, groups)
  expect(places(side, groups)).toEqual([
    [0, 0, 230, 80],
    [0, 90, 230, 80],
    [0, 180, 230, 80],
  ])
  expect(left.note).toEqual({ text: expect.objectContaining({ 'zh-TW': '點左側的輸出，展開到這裡' }), x: 240, y: 0, width: 460, height: 650 })
  expect(left.height).toBe(650)
  const right = { options: { side: 'right' } }
  expect(places(side, groups, right).map(([x]) => x)).toEqual([470, 470, 470])
  expect(arrange(side, groups, right).note).toEqual({ text: expect.objectContaining({ 'zh-TW': '點右側的輸出，展開到這裡' }), x: 0, y: 0, width: 460, height: 650 })
})

test('收合側欄只有一組而且視窗太窄_折疊後在上面，說明在下面', () => {
  const change = { area: { width: 500, height: 650 }, options: { side: 'right' } }
  expect(places(side, [shut('a')], change)).toEqual([[0, 0, 245, 80]])
  const { height, note } = arrange(side, [shut('a')], change)
  expect(note).toEqual({ text: expect.objectContaining({ 'zh-TW': '點上方的輸出，展開到這裡' }), x: 0, y: 90, width: 500, height: 560 })
  expect(height).toBe(650)
})

test('收合側欄視窗太窄_下面放不下兩行說明時不顯示，也不增加整體高度', () => {
  const groups = [shut('a'), shut('b'), shut('c')]
  // 兩列各 80，下面從 180 開始
  const at = (height: number) => arrange(side, groups, { area: { width: 500, height } })
  expect(at(222).note).toMatchObject({ y: 180, height: 42 })
  expect(at(221)).toEqual({ height: 170, boxes: at(222).boxes })
  expect(at(120)).toEqual({ height: 170, boxes: at(222).boxes })
})

test('收合側欄的群組比畫面高_說明仍在一開始看得到的高度內', () => {
  const groups = Array.from({ length: 12 }, (_, index) => shut(`g${index}`))
  const { height, note } = arrange(side, groups, { area: { width: 700, height: 450 } })
  expect(note).toMatchObject({ y: 0, height: 450 })
  expect(height).toBe(1070)
})

test('收合側欄只剩不能展開的群組_仍在側欄，不顯示說明也不增加整體高度', () => {
  const fixed = [shut('a'), shut('b')].map((one) => ({ ...one, foldable: false }))
  expect(arrange(side, fixed)).toEqual({ height: 170, boxes: arrange(side, [shut('a'), shut('b')]).boxes })
  expect(arrange(side, [...fixed, shut('c')]).note).toMatchObject({ x: 240, height: 650 })
})

test('收合側欄的說明_四種語言都有', () => {
  const texts = [{}, { options: { side: 'right' } }, { area: { width: 500, height: 650 } }].map((change) => arrange(side, [shut('a')], change).note!.text)
  for (const text of texts) expect(Object.keys(text).sort()).toEqual(['en', 'ja', 'zh-CN', 'zh-TW'])
  expect(new Set(texts.flatMap((text) => Object.values(text))).size).toBe(12)
})

test('收合側欄展開最高的一組_其他的只往上補位，大小不變', () => {
  expect(places(side, [shut('a', 80), shut('b', 100), shut('c', 60)])).toEqual([
    [0, 0, 230, 80],
    [0, 90, 230, 100],
    [0, 200, 230, 60],
  ])
  expect(places(side, [shut('a', 80), group('b'), shut('c', 60)])).toEqual([
    [0, 0, 230, 80],
    [240, 0, 290, 560],
    [0, 90, 230, 60],
  ])
})

test('收合側欄有展開的群組_沒有說明，全部展開時填滿空間', () => {
  const open = [group('a'), group('b', { width: 400 })]
  expect(arrange(side, [shut('a'), ...open])).not.toHaveProperty('note')
  expect(arrange(side, open)).toEqual(arrange(fill, open))
  expect(arrange(side, [])).toEqual({ height: 0, boxes: {} })
})

test('收合側欄全部折疊但有群組不能縮成一行_放在其餘空間，不顯示說明', () => {
  const unlined = (id: string) => {
    const one = shut(id)
    delete one.forms.line
    return one
  }
  const mixed = [shut('a'), unlined('b')]
  expect(places(side, mixed)).toEqual([
    [0, 0, 230, 80],
    [240, 0, 290, 560],
  ])
  expect(arrange(side, mixed)).not.toHaveProperty('note')
  const none = [unlined('a'), unlined('b')]
  expect(arrange(side, none)).toEqual(arrange(fill, none))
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
