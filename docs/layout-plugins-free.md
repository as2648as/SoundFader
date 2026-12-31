# 寫一種自由移動與縮放的排法

- 目的：做出使用者可以拖曳群組、調整大小的排法，並在折疊、縮放視窗與更新版本後保留使用者排的位置。
- 前置條件：照[寫一種排法](layout-plugins.md)的「建立、檢查與加入」做過一次，知道 `arrange` 的規則。
- 步驟一覽：決定存什麼 → 從存的內容算出位置 → 處理編輯動作 → 測試
- 完成後的結果：`pnpm check:plugin` 顯示「結果：排法可以使用」，拖曳後折疊再展開會回到原位。

動作的欄位與保存的限制見[編輯排法](layout-plugins-editing.md)。這裡說明怎麼把它們組合起來。

## 完整的範例

畫面寬度分成 12 欄，群組可以放在任何一欄，高度以 50px 為一格。存成 `layouts.js` 就能使用：

```js
const VERSION = 1
const COLUMNS = 12
const ROW = 40

const clamp = (value, low, high) => Math.min(high, Math.max(low, value))
const crosses = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width

/** 讀出存的內容；沒有存過、看不懂或版本不同時是 null。以後改格式時，在這裡轉換舊的版本。 */
function read(data) {
  if (data?.version !== VERSION) return null
  const { x, y, w, height, seen } = data
  if (![x, y, w, height, seen].every(Number.isFinite)) return null
  const wide = clamp(Math.round(w), 2, COLUMNS)
  return {
    x: clamp(Math.round(x), 0, COLUMNS - wide),
    y: clamp(y, 0, 20000),
    w: wide,
    height: clamp(height, 0, 4000),
    seen: clamp(seen, 0, 4000),
    direction: ['vertical', 'horizontal'].includes(data.direction) ? data.direction : null,
  }
}

/** 每個群組的格子與位置，由上往下放。 */
function place(input) {
  const { area, gap, groups } = input
  const pitch = (area.width + gap) / COLUMNS
  const cells = groups.map((group, order) => {
    const saved = read(group.data)
    const form = (saved?.direction ?? 'horizontal') === 'vertical' ? 'strips' : 'rows'
    const { min, natural } = group.forms[form]
    const full = Math.max(min.height, saved?.height ?? natural.height)
    return {
      id: group.id,
      order,
      form,
      x: saved?.x ?? 0,
      w: saved?.w ?? COLUMNS,
      direction: saved?.direction ?? null,
      // 沒有存過的接在最下面
      y: saved?.y ?? Infinity,
      seen: saved?.seen ?? 0,
      full: group.folded ? (saved?.height ?? natural.height) : full,
      height: group.folded ? natural.height : full,
      least: Math.min(min.width, area.width),
    }
  })
  const last = input.shared?.version === VERSION ? input.shared.last : undefined
  // 由上往下放；上緣一樣高時，最後移動的優先，由別人讓開
  cells.sort((a, b) => a.y - b.y || Number(b.id === last) - Number(a.id === last) || a.order - b.order)

  const boxes = {}
  const done = []
  for (const cell of cells) {
    const width = Math.max(cell.least, cell.w * pitch - gap)
    const box = { x: clamp(cell.x * pitch, 0, area.width - width), y: 0, width, height: cell.height, form: cell.form }
    const above = done.filter((other) => crosses(box, other.box))
    // 上面的群組比存檔時高或矮多少，就跟著移動多少；原本的空隙不變
    const tops = above.map(({ cell: other, box: { y, height } }) => {
      const space = cell.y === Infinity ? gap : Math.max(gap, cell.y - other.y - other.seen)
      return y + height + space
    })
    box.y = tops.length > 0 ? Math.max(...tops) : cell.y === Infinity ? 0 : cell.y
    // 後面的群組用實際的位置計算空隙
    if (cell.y === Infinity) Object.assign(cell, { y: box.y, seen: box.height })
    boxes[cell.id] = box
    done.push({ cell, box })
  }
  return { cells, boxes, pitch }
}

const board = {
  api: 1,
  id: 'board',
  name: { en: 'Free board', 'zh-TW': '自由擺放' },
  icon: 'M1 1h18v9H1zM22 1h11v13H22zM1 13h11v8H1z',
  edit: { move: 'free', resize: true, direction: true },
  actions: [{ key: 'reset', label: { en: 'Start over', 'zh-TW': '重新開始排列' }, scope: 'overview', edit: true }],

  arrange(input) {
    const { boxes } = place(input)
    const height = Math.max(0, ...Object.values(boxes).map((box) => box.y + box.height))
    return { height, boxes, guides: { columns: COLUMNS, rowHeight: ROW } }
  },

  change(input, action) {
    if (action.kind === 'action') {
      return { data: Object.fromEntries(input.groups.map(({ id }) => [id, null])), shared: null }
    }
    const { cells, boxes, pitch } = place(input)
    const cell = cells.find(({ id }) => id === action.id)
    if (!cell) return {}
    const step = ROW + input.gap
    const rows = (value) => Math.max(0, Math.round(value / step)) * step
    const tall = (value) => clamp(rows(value + input.gap) - input.gap, step * 2 - input.gap, 4000)
    const folded = input.groups.find(({ id }) => id === cell.id).folded

    // 記下畫面上看到的樣子：之後折疊或展開時，才知道差多少
    for (const one of cells) Object.assign(one, { y: boxes[one.id].y, seen: boxes[one.id].height })
    if (action.kind === 'move') {
      cell.x = Math.round(action.x / pitch)
      cell.y = rows(action.y)
    } else if (action.kind === 'resize' || (action.kind === 'step' && action.resize)) {
      const { width, height } = boxes[cell.id]
      const wanted = action.kind === 'resize' ? action : { width: width + action.dx * pitch, height: height + action.dy * step }
      cell.w = Math.round((wanted.width + input.gap) / pitch)
      // 折疊時的高度不是使用者要的高度
      if (!folded) cell.full = cell.seen = tall(wanted.height)
    } else if (action.kind === 'step') {
      cell.x += action.dx
      const from = cell.y
      if (action.dy !== 0) cell.y = rows(from) + action.dy * step
      // 和擋住的群組互換先後，否則往上會被推回來，往下會一直推著它走
      const blocking = cells.filter((one) => {
        const box = boxes[one.id]
        const meets = box.y < cell.y + cell.seen && cell.y < box.y + box.height
        return action.dy !== 0 && one !== cell && crosses(box, boxes[cell.id]) && meets
      })
      if (blocking.length > 0) {
        const [first, second] = action.dy < 0 ? [[cell], blocking] : [blocking, [cell]]
        const top = Math.min(from, ...blocking.map((one) => one.y))
        const below = top + Math.max(...first.map((one) => one.seen)) + input.gap
        for (const one of first) one.y = top
        for (const one of second) one.y = below
      }
    } else if (action.kind === 'direction') cell.direction = action.direction
    else return {}

    const data = Object.fromEntries(
      cells.map(({ id, x, y, w, full, seen, direction }) => {
        const wide = clamp(w, 2, COLUMNS)
        return [id, { version: VERSION, x: clamp(x, 0, COLUMNS - wide), y: Math.max(0, y), w: wide, height: full, seen, direction }]
      }),
    )
    return { data, shared: { version: VERSION, last: cell.id } }
  },
}

export default [board]
```

## 決定存什麼

| 要考慮的 | 做法 |
|---|---|
| 視窗會改變大小 | 水平方向存第幾欄與占幾欄，不存 px；`arrange` 再依 `area.width` 換算 |
| 群組會折疊 | 存展開時的高度，另外存調整當下看到的高度，見「折疊後還原」 |
| 之後會改格式 | 每一份都寫 `version`，見「資料的版本」 |
| 群組會增加 | 沒有存過的排在最下面，不改變其他群組。第一次調整就把全部群組的位置一起存，見[編輯排法](layout-plugins-editing.md)的「第一次使用」 |
| 重新開始時有群組隱藏 | 它的舊內容清不掉，見[編輯排法](layout-plugins-editing.md)的「重新開始」 |
| 隱藏或裝置不在的群組再出現 | 它的內容仍是舊的，可能和現在的重疊，由 `arrange` 推開 |

`shared` 放不屬於單一群組的內容，例如範例的「最後移動的是哪一個」。它記的群組可能已經不在，找不到時要當成沒有記。

## 拖曳與預覽

- 拖曳途中，主程式每移動一次就執行 `change`，再把結果交給 `arrange` 顯示，放開後才存檔。`input` 一直是拖曳開始時的，所以不用記住途中的狀態。
- `move` 的 `x`、`y` 是群組的左上角被拖到哪裡，要自己對齊格線。主程式在 `arrange` 給的位置畫出放開後會放在哪裡。
- 位置被佔用時，決定由誰讓開。範例由上往下放，上緣一樣高時拖曳的那個優先；拖到別人的中間時，拖曳的那個排到它的下面。
- 縮放時，`resize` 的寬高從目前的外框算起。外框可能比格子小時，不能直接換算成格數，見[編輯排法](layout-plugins-editing.md)的「縮放」。
- 拖回原位時可以傳回 `{}` 或相同的內容。傳回 `{}` 不會存檔。
- 方向鍵每按一次執行一次 `step`，並馬上存檔；下一次的 `input` 已經包含上一次的結果。擋到群組時要和它互換先後：往上只移一格會被推回原位，往下只移一格會一直推著下面的群組走，永遠過不去。兩個群組的位置都要改，更下面的群組才會留在原位。
- 格線要和位置的算法一致：第 `n` 欄的左邊是 `n * (area.width + gap) / columns`，第 `n` 列的上緣是 `n * (rowHeight + gap)`。

## 折疊後還原

折疊與展開只改變 `folded`，不會執行 `change`，主程式會用同一份存的內容再執行一次 `arrange`。所以還原不需要另外處理，只要遵守兩件事：

1. 折疊造成的位置不寫進 `data`。`arrange` 不能存檔，每次都從使用者最後調整的結果重新計算。
2. 使用者在有群組折疊時調整位置，`change` 要一起記下當時看到的樣子。範例把每個群組的高度存在 `seen`：
   - 之後展開，實際高度比 `seen` 多多少，下面的群組就往下移多少。
   - 之後折疊，少多少就往上移多少。
   - 群組之間的空隙一直是使用者調整時的空隙。

範例折疊後，下面的群組一律跟著往上移，並保留空隙。要讓刻意留空的群組停在原位時，只在空隙剛好等於 `gap` 時才跟著移動。

折疊的群組仍可以拖曳與調整大小。這時的高度是折疊後的高度，不能當成使用者想要的高度存起來。

## 資料的版本

- 每一份 `data` 與 `shared` 都寫 `version`，讀取時先檢查。
- 改格式時把版本加 1，並在讀取時把舊的轉成新的。`arrange` 不能存檔，所以舊的內容會留到使用者下一次調整，轉換的程式要一直保留。
- 遇到比自己新的版本時，當成沒有存過，不要猜。使用者可能裝回舊的插件；沒有調整就不會覆寫。
- 不只檢查版本：每個數字都要確認是有限的，並限制在合理的範圍。

```js
function read(data) {
  if (data?.version === 1) data = { ...data, version: 2, w: data.w * 2, x: data.x * 2 } // 第 2 版改成 24 欄
  if (data?.version !== 2) return null
  // …檢查每個欄位
}
```

## 測試

1. 執行合格測試。它會用各種大小、折疊與壞掉的內容，把每一種動作都執行一次：

   ```sh
   pnpm check:plugin <插件資料夾>
   ```

2. 合格測試不知道排法想要的結果，所以拖曳後的位置要自己寫測試。排法只是計算，用 Node.js 就能測，不需要 SoundFader。下面存成 `layouts.test.mjs`，再執行 `node --test`：

   ```js
   import assert from 'node:assert/strict'
   import { test } from 'node:test'
   import layouts from './layouts.js'

   const [board] = layouts
   const sizes = (height) => ({
     min: { width: 150, height: Math.min(height, 94) },
     natural: { width: 340, height },
     max: { width: 560, height: Math.max(height, 560) },
   })
   const group = (id, { folded = false, data = null } = {}) => {
     const height = folded ? 84 : 290
     return {
       id,
       folded,
       data,
       foldable: true,
       faders: [
         { id: `${id}-in`, master: false, muted: false, soloed: false, idle: false, missing: false },
         { id: `${id}-out`, master: true, muted: false, soloed: false, idle: false, missing: false },
       ],
       shown: folded ? [`${id}-out`] : [`${id}-in`, `${id}-out`],
       ...(folded && { openForms: { strips: sizes(290), rows: sizes(290) } }),
       forms: { strips: sizes(height), rows: sizes(height), ...(folded && { line: sizes(78) }) },
     }
   }
   const input = (groups, shared = null) => ({
     area: { width: 1190, height: 700 },
     gap: 10,
     options: {},
     groups,
     shared,
     pads: null,
   })
   /** 和主程式一樣，存檔後再讀回來；沒列出的保留，null 是清掉。`folded` 是之後折疊的群組。 */
   const after = (before, change, folded = []) => {
     const { data = {}, shared = before.shared } = JSON.parse(JSON.stringify(change))
     const kept = ({ id, data: old }) => (Object.hasOwn(data, id) ? data[id] : old)
     return input(before.groups.map((one) => group(one.id, { folded: folded.includes(one.id), data: kept(one) })), shared)
   }

   test('折疊上面的群組_下面的往上移，展開後回到原位', () => {
     const start = input([group('a'), group('b')])
     const change = board.change(start, { kind: 'move', id: 'b', x: 0, y: 400 })
     const top = (folded) => board.arrange(after(start, change, folded)).boxes.b.y
     assert.equal(top([]), 400)
     assert.equal(top(['a']), 400 - (290 - 84))
     assert.equal(top([]), 400)
   })

   test('方向鍵往下與往上_每次都越過擋住的群組', () => {
     const press = (now, dy) => after(now, board.change(now, { kind: 'step', id: 'a', dx: 0, dy, resize: false }))
     const tops = ({ boxes }) => [boxes.a.y, boxes.b.y]
     const start = input([group('a'), group('b')])
     const down = press(start, 1)
     assert.deepEqual(tops(board.arrange(start)), [0, 300])
     assert.deepEqual(tops(board.arrange(down)), [300, 0])
     assert.deepEqual(tops(board.arrange(press(down, -1))), [0, 300])
   })
   ```

   - 至少要測：拖到空位、拖到別的群組上、每個方向連續按方向鍵、折疊後調整再展開、視窗變窄再變寬、讀取舊版本的內容。

3. 在預覽裡實際拖曳。預覽用假資料，不會碰到電腦的聲音，存檔後畫面會自動更新：
   - 暫時把排法加到 `plugins/layouts/layouts.ts` 的清單，執行 `pnpm dev:ui`，再開啟 `http://localhost:1420/preview.html`。
   - 在工具列的排法面板選它，再按「編輯版面」。
   - 確認滑鼠拖曳、右下角縮放、方向鍵、Shift 加方向鍵、Esc 取消與「重新開始排列」。
   - 試過後把清單改回來。要成為內建排法時，照[編輯排法](layout-plugins-editing.md)的「內建排法」。

4. 在 SoundFader 裡確認。使用獨立的設定與假的 Matrix，就不會影響使用中的聲音，指令見[開發說明](development.md)的「執行」。從「設定 → 加入插件」加入資料夾並選用。
