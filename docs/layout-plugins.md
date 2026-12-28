# 寫一種總覽排法

- 目的：從零建立一個提供總覽排法的插件，並查排法的接口與排列規則。
- 前置條件：Node.js 24.2 以上、Rust 1.101 以上與 SoundFader 的原始碼，檢查指令會用到；執行過 `pnpm install`。
- 內容索引：
  - 「建立、檢查與加入」：從空的資料夾到在 SoundFader 裡使用。
  - 「排法的欄位」至「結果的規則」：接口與排列計算。
  - 編輯、保存與測試見[編輯總覽排法](layout-plugins-editing.md)。

總覽的每一種排法都由插件提供，內建的也一樣：給它看得到的區域與各群組需要的大小，它傳回每個群組的位置。畫面、拖曳、動畫與存檔都由主程式處理，所以寫排法時只需要做計算，不必看主程式的程式碼。

## 建立、檢查與加入

1. 建立資料夾，放進 `plugin.json`。各欄位見[插件開發](plugin-development.md)的「插件資料夾」。

   ```json
   {
     "id": "com.example.my-layouts",
     "name": "My layouts",
     "version": "0.1.0",
     "protocol": "0.1",
     "layouts": "layouts.js"
   }
   ```

2. 在同一個資料夾加上 `layouts.js`，用 `export default` 匯出排法的陣列，最多 32 種。下面每個群組各佔一列：

   ```js
   const stack = {
     api: 1,
     id: 'stack',
     name: { en: 'Stack', 'zh-TW': '一列一組', 'zh-CN': '一行一组', ja: '縦に並べる' },
     icon: 'M1 1h32v6H1zM1 9h32v6H1zM1 17h32v4H1z',
     options: [{ key: 'wide', label: { en: 'Full width', 'zh-TW': '填滿寬度' }, type: 'toggle', default: true }],
     edit: { move: 'order' },
     usesFaderHeight: true,
     arrange({ area, gap, direction, options, groups }) {
       const form = direction === 'vertical' ? 'strips' : 'rows'
       const boxes = {}
       let y = 0
       for (const { id, forms } of groups) {
         const { natural } = forms[form]
         const width = options.wide ? area.width : Math.min(area.width, natural.width)
         boxes[id] = { x: 0, y, width, height: natural.height, form }
         y += natural.height + gap
       }
       return { height: Math.max(0, y - gap), boxes }
     },
   }

   export default [stack]
   ```

3. 用 TypeScript 或分成好幾個檔案時，打包成一個 ES 模組，因為 SoundFader 只載入 `layouts` 指定的那一個檔案。只有一個 `.js` 檔時略過這一步。

   ```sh
   pnpm dlx esbuild layouts.ts --bundle --format=esm --outfile=layouts.js
   ```

   - 型別從 SoundFader 原始碼的 `ui/layout-plugins/api.ts` 匯入，只用 `import type`。`plugins/demo/layouts.ts` 是同一種排法的 TypeScript 寫法。

4. 在 SoundFader 的 repo 檢查，修正列出的問題：

   ```sh
   pnpm check:plugin <插件資料夾>
   ```

   - 使用和內建排法相同的合格測試，內容見[編輯總覽排法](layout-plugins-editing.md)的「測試」。
   - 超過 5 秒沒有結果就停止，並說明停在哪一項。
   - 完成後的結果：顯示「結果：排法可以使用」。

5. 在 SoundFader 的「設定 → 加入插件」選擇這個資料夾並啟用，再從插件的頁面或工具列的「總覽排法」選用。
   - 修改後要先停用插件，再重新加入。

同一個插件可以同時提供裝置與排法，`plugin.json` 兩種都寫即可，例如 `plugins/demo/`。其中一種失敗時，另一種照常使用。

### 執行的方式

- 排法在 SoundFader 的畫面裡執行，拖曳時每移動一次就執行一次，所以要快。能做的事和 SoundFader 相同，因此使用者啟用前會看到提醒。
- 只做計算：不能使用畫面、檔案、網路、時間與亂數，也不能記住上一次的結果。
- 載入時或第一次排列時讓畫面停住，下次開啟 SoundFader 就不會再載入這個插件；使用者按「重新啟動」才再試一次。

## 排法的欄位

| 欄位 | 內容 |
|---|---|
| `id` | 小寫英數與連字號，最多 32 個字，在同一個插件裡不重複。存檔用「插件的 `id`/排法的 `id`」找回排法與內容，兩者發布後都不可更改 |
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

結果不符合、拋出錯誤，或計算超過 500 毫秒時，主程式改用自己的備用排法顯示並提示一次。使用者的設定與排法存的內容都不會改變。算太久的排法在重新載入畫面前不再執行。

