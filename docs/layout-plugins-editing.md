# 編輯總覽排法

- 目的：查總覽排法的編輯、折疊、動作、保存與測試規則。
- 內容索引：
  - 「編輯」：動作、變更結果、格線與暫時不能操作時的說明。
  - 「自行處理折疊」「自己的動作」：不用進入編輯也能執行的動作。
  - 「存的內容」：保存範圍與格式。
  - 「測試」：共用合格測試與排法專屬測試。
  - 「內建排法」：加入內建排法時要改的地方。
  - 自由移動與縮放的完整範例見[寫一種自由移動與縮放的排法](layout-plugins-free.md)。

## 編輯

除了 `toggle`，使用者編輯版面時才有這些動作。在 `edit` 寫出支援的，主程式就會提供操作方式；除了 `move: 'order'`，都要另外寫 `change`。

| `edit` | 使用者怎麼操作 | 傳給 `change` 的動作 |
|---|---|---|
| `move: 'order'` | 拖曳標題，或在標題的圓點按方向鍵，和其他群組換順序 | 沒有，主程式直接換順序 |
| `move: 'free'` | 拖曳標題放到任何位置 | `move`：群組左上角想放的 `x`、`y` |
| | 在標題的圓點按方向鍵 | `step`：`dx`、`dy` 是 -1、0 或 1，`resize` 是 false |
| `resize` | 拖曳右下角 | `resize`：想要的 `width`、`height` |
| | 在標題的圓點按 Shift 加方向鍵 | `step`：`resize` 是 true |
| `direction` | 按標題右邊的按鈕，切換這個群組的方向 | `direction`：要改成的方向 |
| `reset` | 按「總覽排法」裡的「重新開始排列」 | `reset` |
| `toggle` | 點標題、按箭頭，或在右鍵選單折疊與展開 | `toggle`，見「自行處理折疊」 |

- `move` 與 `resize` 是滑鼠的位置換算的，可能是小數、負數或超出區域，要自行對齊與限制。
- `direction` 的按鈕依目前的 `form` 決定要換成哪一個方向：`strips` 換成橫向，其他換成直向。
- `move: 'free'` 拖曳時，主程式會在 `arrange` 給的位置畫出放開後會放在哪裡。
- 之後可能增加新的動作，只會傳給有宣告的排法。用 `if` 逐一判斷 `action.kind`，不認得的傳回 `{}`。

`change(input, action)` 傳回要存的內容，沒有改變的欄位不用寫；什麼都不改就傳回 `{}`：

| 欄位 | 內容 |
|---|---|
| `data` | 群組的 `id` 對應要替它存的內容，只列有改變的；null 是清掉 |
| `shared` | 整個排法共用的內容；null 是清掉 |
| `order` | 新的順序，要列出 `input.groups` 的每一個群組 |
| `folded` | 群組的 `id` 對應要不要折疊，只列要改變的；宣告 `edit.toggle` 才能用 |

拖曳時每移動一次就執行 `change`，把結果交給 `arrange` 顯示預覽。每次的 `input` 都是拖曳開始時的，所以不用處理累加；群組的高度是實際量到的。放開後才存檔，一次拖曳只存一次；傳回 `{}` 時回到拖曳前的樣子，也不存檔。按 Esc 就恢復。

鍵盤與按鈕的動作每執行一次就存檔一次。`change` 拋出錯誤、傳回不正確的內容或超過 500 毫秒時，這一次動作沒有作用，也不提示；拖曳中則維持上一次的預覽。

### 格線

`arrange` 的結果可以加上 `guides: { columns, rowHeight }`，編輯時會畫在群組後面。整個寬度平分成 `columns` 欄，欄與列之間都隔著 `gap`：

- 第 `n` 欄的左邊是 `n * (area.width + gap) / columns`。
- 第 `n` 列的上緣是 `n * (rowHeight + gap)`。

### 目前不能移動與縮放

視窗太窄等原因讓排法暫時不能移動與縮放時，在 `arrange` 的結果加上 `locked`，內容是給使用者看的原因，至少要有英文：

```js
return { height, boxes, locked: { en: 'The window is too narrow', 'zh-TW': '視窗太窄' } }
```

- 編輯時主程式在群組上方顯示原因，並收起移動的圓點與縮放角。`change` 不會收到 `move`、`resize` 與 `step`。
- 換方向、重新開始、折疊與自己的動作仍可使用，位置是暫時的就不要存。
- 可以操作時不要寫。

## 自行處理折疊

折疊與展開預設由主程式切換那一個群組。宣告 `edit: { toggle: true }` 後改由排法決定，例如一次只展開一組：

```js
change({ groups }, action) {
  if (action.kind !== 'toggle') return {}
  const opens = groups.find(({ id }) => id === action.id).folded
  const others = groups.filter(({ id, folded }) => opens && !folded && id !== action.id)
  return { folded: { ...Object.fromEntries(others.map(({ id }) => [id, true])), [action.id]: !opens } }
}
```

- `action.id` 的 `folded` 是動作前的狀態。
- 傳回 `{}` 就不改變。拋出錯誤或內容不正確時，主程式照預設的方式切換，使用者才不會打不開。
- 可以同時傳回 `data`、`shared` 與 `order`，和 `folded` 一起存檔。
- 折疊的狀態屬於使用者，不屬於排法：換排法時保留，「折疊其他群組」「展開全部群組」、AI 與跳到某支推桿也會直接改變它。`arrange` 要能處理任何一種組合。

## 自己的動作

`actions` 宣告的動作由主程式放進選單，不用進入編輯就能執行：

```js
actions: [
  { key: 'favorite', label: { en: 'Add to or remove from favorites', 'zh-TW': '加入或移出常用' }, scope: 'group' },
  { key: 'clear', label: { en: 'Clear favorites', 'zh-TW': '清空常用' }, scope: 'overview' },
]
```

| `scope` | 放在哪裡 | 傳給 `change` 的動作 |
|---|---|---|
| `group` | 每個群組的右鍵選單 | `action`：`key` 與群組的 `id` |
| `overview` | 「總覽排法」 | `action`：只有 `key` |

- `key` 是小寫英數與連字號，最多 32 個字，不重複。
- `label` 是固定的，不能依狀態改變，所以同一個動作要能開也能關時，寫成「加入或移出」。
- 只能改變排法存的內容、順序與折疊，不能改變音量、靜音、獨奏或裝置。

## 存的內容

下次執行時，`data` 從 `group.data`、`shared` 從 `input.shared` 傳回來。格式由排法自己決定，只能是 JSON。

- 每個群組的 `data` 最多 2 KB，`shared` 最多 16 KB，都不能超過 16 層。
- 和單一群組有關的放在 `data`：它跟著群組，裝置拔除再接回來也會保留。`shared` 放不屬於任何群組的，例如區塊的數量。
- 每種排法存的內容分開，換成別種再換回來仍然在。
- **看不懂時不可以拋出錯誤**，要當成沒有存過。內容可能來自較舊或較新的版本，也可能由 AI 修改；`data` 提到的東西也可能已經不在 `shared` 裡。
- 只存使用者調整的結果。因為展開、折疊、換方向或視窗大小而移動的位置不要存；需要時，存使用者調整當下的狀態。
- `change` 只會拿到看得到的群組。隱藏或裝置不在的群組可能之後才出現，內容仍是舊的，位置可能和現在的群組重疊。

一次動作的 `data`、`shared`、`order` 與 `folded` 會一起存檔，也一起復原。

## 測試

`pnpm check:plugin <插件資料夾>` 對每一種排法執行合格測試，內建的排法也用同一組：

- `select` 挑選的推桿符合規則，重複執行的結果相同。
- 不同的區域大小、0 到 12 個群組、折疊、方向與選項的組合，都符合「結果的規則」。
- `move` 不是 `free` 時，直向保持輸入順序；橫向保持同欄內順序，跨欄依欄高分配。折疊與展開的群組可以分開放，不同區塊的順序也不比較。
- 量到的高度和估計不同時，寬度與 `form` 不變。
- 不修改傳入的內容；重複執行、經過 JSON 的結果都相同。
- 存的內容壞掉時不會拋出錯誤。
- 每一種支援的動作 (包含折疊與自己的動作) 都執行一次，位置包含超出範圍的，傳回的內容可以存檔，套用後仍然符合規則。
- 檢查指令另外確認只有一個檔案、宣告的欄位正確，而且每次執行不超過 500 毫秒。

合格測試不知道排法想要的結果。排法特有的行為，例如換行、對齊與拖曳後的位置，要自己寫測試，寫法見[寫一種自由移動與縮放的排法](layout-plugins-free.md)的「測試」。

## 內建排法

內建排法和外部的寫法相同，放在這個 repo 的 `plugins/layouts/`：

1. 建立 `plugins/layouts/<代號>/index.ts`，用 `export const` 匯出一種排法。幾種排法共用的計算放在 `plugins/layouts/shared/`。
   - 主程式的程式碼只能匯入 `ui/layout-plugins/api.ts` 的型別。
2. 加到 `plugins/layouts/layouts.ts` 的清單。清單的順序就是畫面上的順序。
   - 合格測試與 Web Worker 的檢查會自動包含它。
3. 特有的行為寫在 `plugins/layouts/layouts.test.ts`，較多時放在自己的資料夾，例如 `plugins/layouts/grid/grid.test.ts`。拖曳等操作寫在 `tests/e2e/`，照 `tests/e2e/layout-free.spec.ts` 的方式。
4. 更新列出內建排法的測試：`tests/e2e/` 的 `overview-layout.spec.ts`、`settings.spec.ts`、`smallest.spec.ts` 與 `fixtures.ts` 的 `chooseLayout`，以及 `tests/app/layouts.spec.ts` 與 `scripts/build-plugin.test.ts`。
5. 執行 `pnpm check`，再執行 `pnpm build` 與 `pnpm check:app`。

內建排法有選項或存的內容時，把格式寫進 [ai-operations.md](ai-operations.md) 的 `settings.update` 或 `group.arrange`，AI 工具才知道怎麼設定。
