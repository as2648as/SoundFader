import type { Box, Input, LayoutPlugin } from './api.ts'

/**
 * 測試用的排法，不登記給使用者選。它用到接口的每一種動作、選項與存檔內容，
 * 確認主程式不必等真的排法用到才發現缺少什麼。
 *
 * 畫面分成 8 欄，每個群組各自記住位置、大小與方向；共用的內容記住最後調整的群組，重疊時由它優先。
 * 介面測試會把整個函式放進頁面執行，所以不能使用外面的變數。
 */
export function createTestCells(): LayoutPlugin {
  interface Cell {
    x: number
    y: number
    w: number
    h: number
    vertical: boolean
  }
  const COLUMNS = 8
  const ROW = 40

  const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, Math.round(value)))
  const inside = ({ x, y, w, h, vertical }: Cell): Cell => {
    const wide = clamp(w, 1, COLUMNS)
    return { x: clamp(x, 0, COLUMNS - wide), y: clamp(y, 0, 200), w: wide, h: clamp(h, 2, 40), vertical }
  }

  function cellOf({ groups, options }: Input, index: number): Cell {
    const saved = groups[index].data as Partial<Cell> | null
    if (saved && [saved.x, saved.y, saved.w, saved.h].every(Number.isFinite)) return inside(saved as Cell)
    const place = options.reverse ? groups.length - 1 - index : index
    return { x: 0, y: place * 9, w: COLUMNS, h: 8, vertical: options.direction === 'vertical' }
  }

  return {
    api: 1,
    id: 'test-cells',
    name: { en: 'Cells', 'zh-TW': '測試格子' },
    icon: 'M1 1h32v20H1z',
    options: [
      {
        key: 'direction', label: { en: 'Direction', 'zh-TW': '方向' }, type: 'choice', default: 'horizontal', bar: true,
        choices: [{ value: 'vertical', label: { en: 'Vertical', 'zh-TW': '直向' } }, { value: 'horizontal', label: { en: 'Horizontal', 'zh-TW': '橫向' } }],
      },
      { key: 'reverse', label: { en: 'Reverse', 'zh-TW': '反過來' }, type: 'toggle', default: false },
      { key: 'indent', label: { en: 'Indent', 'zh-TW': '內縮' }, type: 'number', min: 0, max: 40, step: 10, default: 0 },
    ],
    edit: { move: 'free', resize: true, direction: true },
    actions: [{ key: 'reset', label: { en: 'Start over', 'zh-TW': '重新開始排列' }, scope: 'overview', edit: true }],
    look: ({ direction }) => ({ form: direction === 'vertical' ? 'strips' : 'rows' }),

    arrange(input) {
      const { area, gap, groups, shared, options } = input
      const indent = options.indent as number
      const pitch = (area.width - indent + gap) / COLUMNS
      const latest = (shared as { latest?: unknown } | null)?.latest
      const placed = groups.map((group, index): Box & { id: string } => {
        const cell = cellOf(input, index)
        const form = cell.vertical ? 'strips' : 'rows'
        const { min } = group.forms[form]!
        const width = Math.max(Math.min(min.width, area.width), Math.floor(cell.w * pitch - gap))
        const x = Math.max(0, Math.min(indent + Math.round(cell.x * pitch), area.width - width))
        const height = Math.max(min.height, cell.h * (ROW + gap) - gap)
        return { id: group.id, form, x, y: cell.y * (ROW + gap), width, height }
      })
      placed.sort((a, b) => Number(b.id === latest) - Number(a.id === latest) || a.y - b.y || a.x - b.x)

      const boxes: Record<string, Box> = {}
      let height = 0
      for (const { id, ...box } of placed) {
        // 重疊的往下移
        for (let hit; (hit = Object.values(boxes).find((other) => overlaps(box, other))); ) box.y = hit.y + hit.height + gap
        boxes[id] = box
        height = Math.max(height, box.y + box.height)
      }
      return { height, boxes, guides: { columns: COLUMNS, rowHeight: ROW } }
    },

    change(input, action) {
      const { area, gap, groups, options } = input
      if (action.kind === 'action') return { data: Object.fromEntries(groups.map(({ id }) => [id, null])), shared: null }
      const indent = options.indent as number
      const [column, row] = [(area.width - indent + gap) / COLUMNS, ROW + gap]
      const cell = cellOf(input, groups.findIndex(({ id }) => id === action.id))
      if (action.kind === 'direction') cell.vertical = action.direction === 'vertical'
      if (action.kind === 'move') Object.assign(cell, { x: (action.x - indent) / column, y: action.y / row })
      if (action.kind === 'resize') Object.assign(cell, { w: action.width / column, h: action.height / row })
      if (action.kind === 'step') {
        cell[action.resize ? 'w' : 'x'] += action.dx
        cell[action.resize ? 'h' : 'y'] += action.dy
      }
      return { data: { [action.id]: { ...inside(cell) } }, shared: { latest: action.id } }
    },
  }

  function overlaps(a: Box, b: Box): boolean {
    return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
  }
}
