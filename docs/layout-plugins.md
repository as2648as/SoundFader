# 寫一種總覽排法

總覽的每一種排法都是一個插件：給它看得到的區域與各群組需要的大小，它傳回每個群組的位置。畫面、拖曳、動畫與存檔都由主程式處理，所以寫排法時只需要做計算，不必看主程式的程式碼。

這裡說的是內建在 SoundFader 裡的排列插件，和控制其他軟體的[插件](plugin-development.md)無關。目前不能另外安裝。

## 開始

一種排法是 `ui/layout-plugins/` 裡的一個資料夾，從 `index.ts` 輸出一個物件。下面是完整的例子，每個群組各佔一列：

```ts
// ui/layout-plugins/stack/index.ts
import type { LayoutPlugin } from '../api.ts'

export const stack: LayoutPlugin = {
  api: 1,
  id: 'stack',
  name: { en: 'Stack', 'zh-TW': '一列一組', 'zh-CN': '一行一组', ja: '縦に並べる' },
  icon: 'M1 1h32v6H1zM1 9h32v6H1zM1 17h32v4H1z',
  options: [{ key: 'wide', label: { en: 'Full width', 'zh-TW': '填滿寬度' }, type: 'toggle', default: true }],
  edit: { move: 'order' },
  usesFaderHeight: true,
  arrange({ area, gap, direction, options, groups }) {
    const form = direction === 'vertical' ? 'strips' : 'rows'
    const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
    let y = 0
    for (const { id, forms } of groups) {
      const { natural } = forms[form]!
      const width = options.wide ? area.width : Math.min(area.width, natural.width)
      boxes[id] = { x: 0, y, width, height: natural.height, form }
      y += natural.height + gap
    }
    return { height: Math.max(0, y - gap), boxes }
  },
}
```

在 `ui/layout-plugins/index.ts` 匯入並加到 `LAYOUT_PLUGINS`，就會出現在工具列的「總覽排法」，也會自動受檢查：

```sh
pnpm vitest run ui/layout-plugins    # 合格測試，不必另外寫
pnpm dev:ui                          # 開啟 http://localhost:1420/preview.html 試用
```

型別都在 `ui/layout-plugins/api.ts`。只能從那裡匯入型別；排法之間共用的計算放在 `ui/layout-plugins/shared/`。不能使用畫面、檔案、網路、時間與亂數，也不能記住上一次的結果。

## 插件的欄位

| 欄位 | 內容 |
|---|---|
| `id` | 小寫英數與連字號，最多 32 個字。存檔用它找回排法與內容，發布後不可更改 |
| `name` | 至少要有英文，其他語言沒寫時改用英文。`label` 也一樣 |
| `icon` | 34 x 22 的 SVG path，畫成填滿的圖形 |
| `options` | 選項，由主程式畫在「總覽排法」裡 |
| `edit` | 編輯版面時支援的動作，見「編輯」 |
| `usesFaderHeight` | 是否顯示「推桿高度」。不適用時固定當成自動高度 |

選項有三種，值從 `input.options` 取得，已經補上預設值並檢查過：

- `choice`：從 `choices` 選一個，值是文字。
- `toggle`：開或關。
- `number`：`min` 到 `max` 的數字，用拉桿調整。

## 排列

`arrange(input)` 傳回每個群組的位置。座標從內容區的左上角開始，單位是 px。

| 傳入 | 內容 |
|---|---|
| `area` | 看得到的區域。結果可以比它高，畫面會捲動；不能比它寬 |
| `gap` | 群組之間要留的間距 |
| `direction` | 狀態列選的方向 |
| `fixedHeight` | 使用者固定了推桿高度，這時不要把群組拉高 |
| `groups` | 要排的群組，依輸出的順序。可能是空的 |
| `shared` | 上次替整個排法存的內容，沒有時是 null |

編輯版面時會列出隱藏的群組，它們不會傳進來；主程式把它們接在結果的下面。

### 呈現方式

每個群組可以選一種 `form`，同一個畫面可以混用：

| `form` | 樣子 | 可以用的群組 |
|---|---|---|
| `strips` | 直向推桿並排 | 全部 |
| `rows` | 橫向推桿，一支一列 | 全部 |
| `line` | 名稱與總輸出縮成窄的一格，適合放在側欄 | 只有折疊的 |

`folded` 是使用者折疊的群組。有沒有折疊由主程式記住，換排法時不變；折疊後用哪一種 `form` 由排法決定。目前折疊時一律只顯示總輸出，用 `strips` 或 `rows` 時也只畫一支，`forms` 的大小已經依此計算。

`group.forms[form]` 是用這種方式畫時需要的大小：

| 大小 | 寬 | 高 |
|---|---|---|
| `min` | 再窄就不好操作 | 再矮就會被切掉 |
| `natural` | 剛好放得下內容 | 剛好放得下內容 |
| `max` | 再寬只是多出空白 | 再高只是多出空白 |

- 直向自動高度時，給的高度比 `natural` 矮，推桿會縮短；比較高時推桿會拉長。
- 橫向的群組比 `natural` 矮時，在群組裡面捲動；比較高時每一列平均拉高。
- `max` 只是建議，超過也可以。

### 推桿

`group.faders` 列出這個群組的推桿，依畫面順序，包含總輸出。折疊時仍列出全部，不含使用者隱藏的。每一支有：

| 欄位 | 內容 |
|---|---|
| `id` | 推桿的代號 |
| `master` | 是不是這個群組的總輸出。有些群組沒有總輸出 |
| `muted`、`soloed` | 靜音、獨奏 |
| `idle` | 程式目前沒有執行 |
| `missing` | 裝置或來源目前不在 |

- 任何一項改變都會重新排列。位置跟著狀態改變，使用者可能操作到一半推桿就移開，所以只在排法的用途需要時使用。
- 沒有音量：音量一直在變，版面不能跟著跳動。推桿的外觀之後可以更換，大小只能依 `forms` 計算。

### 執行兩次

高度要畫出來才知道，所以每次排列都執行兩次：

1. `natural.height` 是估計值。主程式依結果的寬度與 `form` 把群組畫出來。
2. `natural.height` 換成量到的高度，`min.height` 也跟著更新，再執行一次決定位置。

因此寬度與 `form` 不可以依高度決定，否則主程式會沿用第一次的，結果可能重疊。需要依內容多少決定欄數時，改用 `faders.length` (推桿數量) 估計，折疊的群組當成一支。

### 結果的規則

- `boxes` 要有每個群組，不能多也不能少。
- 不重疊，不超出左右邊界，也不高過 `height`。
- 寬高不小於 `min`。區域比 `min.width` 還窄時，寬度可以縮到區域的寬度。
- 數字都是有限的。

結果不符合、拋出錯誤，或計算超過 500 毫秒時，主程式改用「靠左貼齊」顯示並提示一次。使用者的設定與排法存的內容都不會改變。算太久的排法在重新載入畫面前不再執行。

## 編輯

使用者編輯版面時才有這些動作。在 `edit` 寫出支援的，主程式就會提供操作方式；除了 `move: 'order'`，都要另外寫 `change`。

| `edit` | 使用者怎麼操作 | 傳給 `change` 的動作 |
|---|---|---|
| `move: 'order'` | 拖曳標題，或在標題的圓點按方向鍵，和其他群組換順序 | 沒有，主程式直接換順序 |
| `move: 'free'` | 拖曳標題放到任何位置 | `move`：群組左上角想放的 `x`、`y` |
| | 在標題的圓點按方向鍵 | `step`：`dx`、`dy` 是 -1、0 或 1，`resize` 是 false |
| `resize` | 拖曳右下角 | `resize`：想要的 `width`、`height` |
| | 在標題的圓點按 Shift 加方向鍵 | `step`：`resize` 是 true |
| `direction` | 按標題右邊的按鈕，切換這個群組的方向 | `direction`：要改成的方向 |
| `reset` | 按「總覽排法」裡的「重新開始排列」 | `reset` |

- `move` 與 `resize` 是滑鼠的位置換算的，可能是小數、負數或超出區域，要自行對齊與限制。
- `direction` 的按鈕依目前的 `form` 決定要換成哪一個方向：`strips` 換成橫向，其他換成直向。
- `move: 'free'` 拖曳時，主程式會在 `arrange` 給的位置畫出放開後會放在哪裡。

`change(input, action)` 傳回要存的內容，沒有改變的欄位不用寫；什麼都不改就傳回 `{}`：

| 欄位 | 內容 |
|---|---|
| `data` | 群組的 `id` 對應要替它存的內容，只列有改變的；null 是清掉 |
| `shared` | 整個排法共用的內容；null 是清掉 |
| `order` | 新的順序，要列出 `input.groups` 的每一個群組 |

拖曳時每移動一次就執行 `change`，把結果交給 `arrange` 顯示預覽。每次的 `input` 都是拖曳開始時的，所以不用處理累加；群組的高度是實際量到的。放開後才存檔，按 Esc 就恢復。

### 格線

`arrange` 的結果可以加上 `guides: { columns, rowHeight }`，編輯時會畫在群組後面。整個寬度平分成 `columns` 欄，欄與列之間都隔著 `gap`：

- 第 `n` 欄的左邊是 `n * (area.width + gap) / columns`。
- 第 `n` 列的上緣是 `n * (rowHeight + gap)`。

## 存的內容

下次執行時，`data` 從 `group.data`、`shared` 從 `input.shared` 傳回來。格式由排法自己決定，只能是 JSON。

- 每個群組的 `data` 最多 2 KB，`shared` 最多 16 KB，都不能超過 16 層。
- 和單一群組有關的放在 `data`：它跟著群組，裝置拔除再接回來也會保留。`shared` 放不屬於任何群組的，例如區塊的數量。
- 每種排法存的內容分開，換成別種再換回來仍然在。
- **看不懂時不可以拋出錯誤**，要當成沒有存過。內容可能來自較舊或較新的版本，也可能由 AI 修改；`data` 提到的東西也可能已經不在 `shared` 裡。
- 只存使用者調整的結果。因為展開、折疊、換方向或視窗大小而移動的位置不要存；需要時，存使用者調整當下的狀態。
- `change` 只會拿到看得到的群組。隱藏或裝置不在的群組可能之後才出現，內容仍是舊的，位置可能和現在的群組重疊。

一次動作的 `data`、`shared` 與 `order` 會一起存檔，也一起復原。

## 測試

`ui/layout-plugins/conformance.test.ts` 自動檢查每一種登記的排法，新增時不必修改：

- 不同的區域大小、0 到 12 個群組、折疊、方向與選項的組合，都符合「結果的規則」。
- `move` 不是 `free` 時，後面的群組不會排到前面的左上方。折疊與展開的群組可以分開放。
- 量到的高度和估計不同時，寬度與 `form` 不變。
- 不修改傳入的內容；重複執行、經過 JSON 的結果都相同。
- 存的內容壞掉時不會拋出錯誤。
- 每一種支援的動作都執行一次，包含超出範圍的位置，傳回的內容可以存檔，套用後仍然符合規則。

`tests/e2e/layout-worker.spec.ts` 另外確認在 Web Worker 執行的結果相同。

這種排法特有的行為，例如換行與對齊，在自己的資料夾加上 `*.test.ts`。`ui/layout-plugins/test-cells.ts` 是測試用的排法，用到每一種動作、選項與存的內容，可以參考寫法；它不會出現在畫面上。

有選項或存的內容時，把格式寫進 [ai-operations.md](ai-operations.md) 的 `settings.update` 或 `group.arrange`，AI 工具才知道怎麼設定。
