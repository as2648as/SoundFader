import type { Box, Change, Input, LayoutPlugin, Text } from '../../../ui/layout-plugins/api.ts'
import { direction, directionOf, faderAlign, look } from '../../../ui/layout-plugins/kit/options.ts'
import { formFor } from '../shared/flow.ts'
import { COLUMNS, firstFit, isSame, move, overlaps, remember, settle, step, type Piece, type Placed } from './cells.ts'
import { complete, MOST_ROWS, NOTHING, readGroup, readShared, writeGroup, writeShared, type Arrangement } from './saved.ts'
import { clamp, itemOf, nearest, next, type Item, type Scale } from './sizes.ts'

const ROW = 38
/** 比這個窄時，並排的群組多半放不下，改成依序往下排。 */
const NARROW = 560

/** 清掉目前方向的排列，全部重新放。 */
const RESET = 'reset'

const LOCKED: Text = {
  en: 'The window is too narrow, so outputs are stacked for now',
  'zh-TW': '視窗太窄，暫時依序往下排',
  'zh-CN': '窗口太窄，暂时依序往下排',
  ja: '幅が狭いため、一時的に順番に並べています',
}

const scaleOf = ({ area, gap }: Input): Scale => ({ gap, column: (area.width + gap) / COLUMNS, row: ROW + gap })

interface Board {
  scale: Scale
  items: Item[]
  /** 使用者調整後的排列；沒有調整過的群組補上位置。 */
  pieces: Piece[]
  shown: Placed
  /** 視窗太窄，位置是暫時的。 */
  isNarrow: boolean
}

function layOut(input: Input): Board {
  const scale = scaleOf(input)
  const direction = directionOf(input.options)
  const reset = readShared(input).reset[direction]
  const items = input.groups.map((group) => {
    const saved = readGroup(group, direction)
    return itemOf(group, saved.turn < reset ? NOTHING : saved, input, scale)
  })

  // 位置重疊時較新的留下，其他的當成新的群組
  const pieces: Piece[] = []
  const placed = items.flatMap(({ id, saved, size }) => (saved.at ? [{ id, turn: saved.turn, at: complete(saved.at, size), size }] : []))
  for (const { id, at, size } of placed.sort((a, b) => b.turn - a.turn || a.at.y - b.at.y || a.at.x - b.at.x)) {
    if (!pieces.some((other) => overlaps(other.at, at))) pieces.push({ id, at, size })
  }
  const fresh = items.filter(({ id }) => !pieces.some((piece) => piece.id === id))

  if (input.area.width < NARROW) {
    const order = [...pieces].sort((a, b) => a.at.y - b.at.y || a.at.x - b.at.x)
    const shown: Placed = new Map()
    for (const { id, size } of [...order, ...fresh]) shown.set(id, firstFit([...shown.values()], size))
    return { scale, items, pieces, shown, isNarrow: true }
  }

  const isFirst = pieces.length === 0
  let shown = settle(pieces)
  // 折疊的群組展開後需要的位置也避開，新的群組才不會擋在那裡
  const taken = [...pieces.map(({ at }) => at), ...shown.values()]
  for (const { id, size, open } of fresh) {
    const at = firstFit(taken, { w: Math.max(size.w, open.w), h: Math.max(size.h, open.h) })
    taken.push(at)
    pieces.push({ id, at, size })
    shown.set(id, { ...at, ...size })
  }
  if (isFirst) shown = settle(pieces)
  return { scale, items, pieces, shown, isNarrow: false }
}

/** 自由擺放：群組可以放在任何一格並調整大小，位置只在使用者調整時改變。 */
export const grid: LayoutPlugin = {
  api: 1,
  id: 'grid',
  name: { en: 'Free placement', 'zh-TW': '自由擺放', 'zh-CN': '自由摆放', ja: '自由配置' },
  icon: 'M1 1h12v8H1zM16 1h17v8H16zM1 12h20v9H1zM24 12h9v9h-9z',
  options: [direction('horizontal'), faderAlign()],
  edit: { move: 'free', resize: true, direction: true },
  actions: [{ key: RESET, label: { en: 'Start over', 'zh-TW': '重新開始排列', 'zh-CN': '重新开始排列', ja: '配置をやり直す' }, scope: 'overview', edit: true }],
  look,

  arrange(input) {
    const { scale, items, shown, isNarrow } = layOut(input)
    const boxes: Record<string, Box> = {}
    for (const { id, form, width: { pixels: width }, height: { pixels: height } } of items) {
      const { x, y } = shown.get(id)!
      boxes[id] = { x: Math.min(Math.floor(x * scale.column), input.area.width - width), y: y * scale.row, width, height, form }
    }
    const height = Math.max(0, ...Object.values(boxes).map((box) => box.y + box.height))
    return { height, boxes, ...(isNarrow ? { locked: LOCKED } : { guides: { columns: COLUMNS, rowHeight: ROW } }) }
  },

  change(input, action) {
    const { groups, options } = input
    const direction = directionOf(options)
    const { turn, reset } = readShared(input)
    const now = Math.max(turn, ...groups.map((group) => readGroup(group, direction).turn)) + 1
    if (action.kind === 'action' && action.key === RESET) {
      const data = Object.fromEntries(groups.map((group) => [group.id, writeGroup(group, direction, null)]))
      return { data, shared: writeShared({ turn: now, reset: { ...reset, [direction]: now } }) }
    }
    if (action.kind !== 'move' && action.kind !== 'resize' && action.kind !== 'step' && action.kind !== 'direction') return {}

    const board = layOut(input)
    const item = board.items.find(({ id }) => id === action.id)
    if (!item) return {}
    const save = (wanted: Placed, changed: Partial<Arrangement> = {}): Change => {
      const places = remember(board.pieces, board.shown, wanted)
      const data: NonNullable<Change['data']> = {}
      for (const { id, group, saved } of board.items) {
        const at = places.get(id)!
        // 只存有改變的；還沒有存過的一起存，之後才不會因為別人移動而重排
        if (id !== item.id && saved.at && isSame(saved.at, at)) continue
        data[id] = writeGroup(group, direction, { ...saved, at, turn: now, ...(id === item.id && changed) })
      }
      return { data, shared: writeShared({ turn: now, reset }) }
    }

    if (action.kind === 'direction') {
      const form = formFor(action.direction) as Item['form']
      if (form === item.form) return {}
      if (!board.isNarrow) return save(board.shown, { form })
      // 太窄時的位置是暫時的，只存方向
      const at = board.pieces.find(({ id }) => id === item.id)?.at ?? null
      return {
        data: { [item.id]: writeGroup(item.group, direction, { ...item.saved, at, turn: now, form }) },
        shared: writeShared({ turn: now, reset }),
      }
    }

    const { scale, shown } = board
    const cells = shown.get(item.id)!
    if (action.kind === 'resize' || (action.kind === 'step' && action.resize)) {
      const widths = item.widths.filter((one) => cells.x + one.cells <= COLUMNS)
      const [width, height] =
        action.kind === 'step'
          ? [next(widths, item.width, action.dx), next(item.heights, item.height, action.dy)]
          : [nearest(widths, item.width, action.width), nearest(item.heights, item.height, action.height)]
      if (width === item.width && height === item.height) return {}
      const drawn = { ...item.saved.drawn, [item.shape]: [width.drawn, height.drawn] as const }
      return save(move(shown, item.id, { ...cells, w: width.cells, h: height.cells }), { drawn })
    }

    const target = {
      ...cells,
      x: clamp(action.kind === 'step' ? cells.x + action.dx : Math.round(action.x / scale.column), 0, COLUMNS - cells.w),
      y: clamp(action.kind === 'step' ? cells.y + action.dy : Math.round(action.y / scale.row), 0, MOST_ROWS),
    }
    if (isSame(target, cells)) return {}
    return save(action.kind === 'step' ? step(shown, item.id, target.x - cells.x, target.y - cells.y) : move(shown, item.id, target))
  },
}
