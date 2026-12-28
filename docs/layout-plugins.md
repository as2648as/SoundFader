# 寫一種總覽排法

- 目的：查總覽排法的接口與排列規則。
- 內容索引：
  - 「開始」至「結果的規則」：插件接口與排列計算。
  - 編輯、保存與測試見[編輯總覽排法](layout-plugins-editing.md)。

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
| `edit` | 編輯版面時支援的動作，見[編輯總覽排法](layout-plugins-editing.md) |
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

- 內建 `fill` 排法的直向自動高度依每列最高的 `min.height` 決定可見列數，平均分配可見列高度並受 `max.height` 限制。其餘列在下方捲動。固定推桿高度時沿用原本列高。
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

