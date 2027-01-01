# 寫一種排法

- 目的：從零建立一個提供主畫面排法的插件，並查排法的接口與排列規則。
- 前置條件：Node.js 24.2 以上、Rust 1.101 以上與 SoundFader 的原始碼，檢查指令會用到；執行過 `pnpm install`。
- 內容索引：
  - 「建立、檢查與加入」：從空的資料夾到在 SoundFader 裡使用。
  - 「排法的欄位」至「結果的規則」：接口與排列計算。
  - 「挑選推桿」「折疊後的副本」「分區」「說明文字」：選填的能力。
  - 編輯、折疊、自己的動作、保存與測試見[編輯排法](layout-plugins-editing.md)。
  - 讓使用者自由擺放與縮放，見[寫一種自由移動與縮放的排法](layout-plugins-free.md)。

主畫面的每一種排法都由插件提供，內建的也一樣。這裡說明只算位置的排法：給它看得到的區域與各群組需要的大小，它傳回每個群組的位置。畫面、拖曳、動畫與存檔都由主程式處理，所以寫排法時只需要做計算，不必看主程式的程式碼。

使用者也能在「設定 → 排法」把同一種排法放進系統匣的小面板，寬 400 px、高最多 620 px。排法不會知道自己放在哪裡，所以窄的區域也要能用；選項與存的內容兩邊共用。

## 建立、檢查與加入

1. 建立資料夾，放進 `plugin.json`。各欄位見[插件開發](plugin-development.md)的「插件資料夾」。

   ```json
   {
     "id": "com.example.my-layouts",
     "name": "My layouts",
     "version": "0.1.0",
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
     options: [
       {
         id: 'direction',
         name: { en: 'Direction', 'zh-TW': '方向', 'zh-CN': '方向', ja: '向き' },
         type: 'choice',
         bar: true,
         items: [
           { id: 'vertical', name: { en: 'Vertical', 'zh-TW': '直向', 'zh-CN': '纵向', ja: '縦' } },
           { id: 'horizontal', name: { en: 'Horizontal', 'zh-TW': '橫向', 'zh-CN': '横向', ja: '横' } },
         ],
         default: 'horizontal',
       },
       { id: 'wide', name: { en: 'Full width', 'zh-TW': '填滿寬度' }, type: 'switch', default: true },
     ],
     edit: { move: 'order' },
     arrange({ area, gap, options, groups }) {
       const form = options.direction === 'vertical' ? 'strips' : 'rows'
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

   - 型別從 SoundFader 原始碼的 `ui/layout-plugins/api.ts` 匯入，只用 `import type`，見下面的「型別」。`plugins/demo/layouts.ts` 的 `stack` 是同一種排法的 TypeScript 寫法，`favorites` 另外示範挑選推桿、自行處理折疊、自己的動作與分區。

4. 在 SoundFader 的 repo 檢查，修正列出的問題：

   ```sh
   pnpm check:plugin <插件資料夾>
   ```

   - 使用和內建排法相同的合格測試，內容見[編輯排法](layout-plugins-editing.md)的「測試」。
   - 超過 5 秒沒有結果就停止，並說明停在哪一項。
   - 完成後的結果：顯示「結果：排法可以使用」。

5. 在 SoundFader 的「設定 → 加入插件」選擇這個資料夾並啟用，再從設定的「排法」或狀態列的排法面板選用。
   - 修改後要先停用插件，再重新加入。

同一個插件可以同時提供裝置、排法、樣式與小工具，做法見[插件開發](plugin-development.md) 的「同時提供好幾種能力」。其中一種失敗時，其他的照常使用。

### 型別

`ui/layout-plugins/api.ts` 只有型別與說明，常用的有：

| 型別 | 用在哪裡 |
|---|---|
| `LayoutPlugin` | 整個排法。寫成 `const stack: LayoutPlugin = { … }` 時，`arrange` 與 `change` 的參數會自動有型別 |
| `Input`、`Group`、`Fader`、`Sizes`、`Form`、`Direction` | `arrange` 與 `change` 傳入的內容 |
| `SelectInput` | `select` 傳入的內容 |
| `Result`、`Box`、`Section`、`Note` | `arrange` 的結果 |
| `Option`、`Choice`、`Look` | 選項，以及依選項決定推桿怎麼畫 |
| `Action`、`Change` | `change` 收到的動作與傳回的內容 |
| `Text` | 多語言的文字 |
| `Json` | `data` 與 `shared` 的內容，讀取前要自行檢查 |

### 執行的方式

- 排法在 SoundFader 的畫面裡執行，拖曳時每移動一次就執行一次，所以要快。能做的事和 SoundFader 相同，因此使用者啟用前會看到提醒。
- 只做計算：不能使用畫面、檔案、網路、時間與亂數，也不能記住上一次的結果。
- 讓畫面停住約 5 秒 (只算持續運算的時間)，SoundFader 會重新載入畫面；5 分鐘內再停住一次，就先不載入所有外部的排法、樣式與小工具。使用者按「重新啟動」或「全部再試一次」才再載入。
- 使用者也可以從系統匣選「不使用外部排法、樣式與小工具重新開啟」，所以排法把設定的按鈕蓋住時仍然能換掉。

## 排法的欄位

| 欄位 | 內容 |
|---|---|
| `id` | 小寫英數與連字號，最多 32 個字，在同一個插件裡不重複。存檔用「插件的 `id`/排法的 `id`」找回排法與內容，兩者發布後都不可更改 |
| `name` | 至少要有英文，其他語言沒寫時改用英文。`label` 也一樣 |
| `icon` | 34 x 22 的 SVG path，畫成填滿的圖形 |
| `options` | 選項，由主程式畫在排法面板與工具列，見「選項」 |
| `look` | 依選項決定推桿怎麼畫，見「推桿的對齊與大小」 |
| `pads` | 自己決定自訂按鈕區的位置，見「自訂按鈕區」 |
| `select` | 挑選各群組要顯示的推桿，見「挑選推桿」 |
| `edit` | 編輯版面與折疊時支援的動作，見[編輯排法](layout-plugins-editing.md) |
| `actions` | 排法自己的動作，見[編輯排法](layout-plugins-editing.md)的「自己的動作」 |

只有 `api`、`id`、`name`、`icon` 與 `arrange` 一定要寫。

### 選項

主程式只依宣告畫出選項並存檔，不認得它們的意思。方向、推桿的寬度、高度與對齊也是一般的選項，需要時由排法自己宣告；每種排法各記一份。
寫法和裝置插件的設定相同，但不能用 `split`，每一種類型與欄位見[插件設定頁參考](plugin-page.md)的「設定」。值從 `input.options` 取得，已經補上預設值並檢查過。
排法另外可以寫：

| 欄位 | 內容 |
|---|---|
| `bar` | `true` 也放在工具列，`'edit'` 只在編輯版面時放；`text` 不能用。放不下時先收起來，所以重要的說明不要只放在那裡；排法面板會列出目前有作用的選項 |
| `hidden` | `true` 時不列在面板與設定，只由排法自己的畫面修改，例如「清單」拖曳邊線改的寬度。仍會存檔與檢查 |
| `measure` | 寫 `'faderHeight'` 或 `'faderWidth'` 時，面板與設定頁的數字在自動時從畫面上量到的推桿高度或寬度開始。推桿樣式的高度固定時，面板不列出 `'faderHeight'` 的選項 |

名稱與說明可以直接寫各種語言 (`{ en: 'Side', 'zh-TW': '側邊' }`，至少要有英文)，或寫語言檔的代號 (`{ key: 'side' }`)。

內建排法的方向、推桿寬度、高度與對齊用 `ui/layout-plugins/kit/options.ts` 的 `direction`、`faderWidth`、`faderHeight` 與 `faderAlign` 產生，可以照著寫，或打包進自己的檔案。

第一次換到這種排法時，SoundFader 會沿用切換前那一種代號 (`id`) 相同、而且這裡接受的值，其他用預設值；用過的恢復上次的選項。所以**代號相同代表意思相同**：和內建的意思相同時用同一個代號，意思不同時換一個。

### 推桿的對齊與大小

`look(options)` 依選項傳回群組裡的推桿怎麼畫，在 `arrange` 之前執行，`forms` 的大小依它計算。沒寫的欄位用預設值：

| 欄位 | 內容 | 預設 |
|---|---|---|
| `form` | 隱藏的群組在編輯版面時，以及改用主程式的備用排法時，用哪一種呈現方式 | `rows` |
| `align` | 直向的推桿在群組裡靠哪一邊：`left`、`center`、`right`。`form` 是 `rows` 時一律置中 | `center` |
| `faderHeight` | `form` 那一種推桿固定多高 (px)：直向是操作區，橫向是整列。null 是依空間調整 | null |
| `faderWidth` | 直向的推桿固定多寬 (px)，總輸出維持樣式原本多出來的寬度，不會比樣式的最窄還窄。null 是依空間調整；`form` 是 `rows` 時沒有作用 | null |

```js
look: ({ direction, height }) => ({
  form: direction === 'vertical' ? 'strips' : 'rows',
  faderHeight: height === 'auto' ? null : height,
})
```

使用者固定高度時，`arrange` 不要再把群組拉高，否則外框會多出空白。固定寬度不必另外處理，`forms` 的寬度已經依它計算。

## 排列

`arrange(input)` 傳回每個群組的位置。座標從內容區的左上角開始，單位是 px。

| 傳入 | 內容 |
|---|---|
| `area` | 看得到的區域。結果可以比它高，畫面會捲動；不能比它寬 |
| `gap` | 群組之間要留的間距 |
| `options` | 使用者選的選項，已經補上預設值 |
| `groups` | 要排的群組，依輸出的順序。編輯版面而且全部隱藏時是空的；完全沒有群組時不執行排法 |
| `shared` | 上次替整個排法存的內容，沒有時是 null |
| `pads` | 自訂按鈕區需要的大小，見「自訂按鈕區」；其他時候是 null |

編輯版面時會列出隱藏的群組，它們不會傳進來；主程式把它們接在結果的下面。

### 呈現方式

每個群組可以選一種 `form`，同一個畫面可以混用：

| `form` | 樣子 | 可以用的群組 |
|---|---|---|
| `strips` | 直向推桿並排 | 全部 |
| `rows` | 橫向推桿，一支一列 | 全部 |
| `line` | 名稱與總輸出縮成窄的一格，適合放在側欄 | 折疊後只顯示總輸出的 |

`folded` 是使用者折疊的群組。沒有來源推桿、只有總輸出的群組不能折疊與展開，`foldable` 是 false，`folded` 固定是 true，所以排法不用另外處理。編輯版面時，隱藏的來源推桿也算，所以用 `foldable` 判斷，不要自己數 `faders`。有沒有折疊由主程式記住，換排法時不變；折疊後用哪一種 `form` 由排法決定。沒有挑選推桿時，折疊的群組只顯示總輸出，用 `strips` 或 `rows` 時也只畫一支。

不是每個群組都有 `line`，使用前先確認 `forms.line` 存在。

`group.forms[form]` 是用這種方式畫目前顯示的推桿 (`group.shown`) 時需要的大小：

| 大小 | 寬 | 高 |
|---|---|---|
| `min` | 再窄就不好操作 | 再矮就會被切掉 |
| `snug` | 推桿縮窄，但名稱、數值與按鈕仍看得清楚。只有一個數字，沒有高度 | |
| `natural` | 剛好放得下內容 | 剛好放得下內容 |
| `max` | 再寬只是多出空白 | 再高只是多出空白 |

大小已經包含每支推桿使用的樣式，排法不必知道是哪一種。同一個群組裡可能混用高度不同的樣式，全部都是固定高度的樣式時，直向的三種高度相同。

- 內建的「依序排列」直向時，全部放得下就把每一列拉高填滿，不超過 `max.height`；放不下時用最矮的高度並往下捲動，必要時稍微拉高，讓下一列露出一部分。
- 直向的群組比 `natural.width` 窄時，推桿跟著縮窄，到 `min.width` 仍放不下才在群組裡左右捲動。「依序排列」先用 `natural.width` 算要幾列，再用 `snug` 算一次，能少一列才縮窄。橫向，或使用者固定了寬度時，`snug` 和 `natural.width` 相同。
- 直向的群組比 `natural` 寬時，推桿不會變寬，左右是空白；要讓外框貼齊內容，寬度用到 `natural.width` 就好。比 `natural` 高或矮時，推桿跟著變長或變短。
- 橫向的群組變寬時，推桿跟著變長。比 `natural` 矮時，在群組裡面捲動；比較高時每一列平均拉高。
- `max` 只是建議，超過也可以。推桿越長越好微調，所以寬度沒有實際的上限，`max.width` 是很大的數字。

折疊的群組另外有 `group.openForms`，格式相同，是展開並顯示全部推桿時需要的大小，用來預留位置。展開的群組沒有這個欄位，因為 `forms` 就是展開時的大小：

```js
const { natural } = (group.openForms ?? group.forms)[form]
```

- 不能展開的群組 (`foldable` 是 false) 和 `forms` 相同。
- 高度一直是估計值，因為沒有畫出來。
- 可以展開的群組沒有 `line`。
- 排法用 `select` 在展開時少顯示幾支推桿的話，實際的大小會比較小。

### 推桿

`group.faders` 列出這個群組的推桿，依畫面順序，包含總輸出。折疊時仍列出全部，不含使用者隱藏的。每一支有：

| 欄位 | 內容 |
|---|---|
| `id` | 推桿的代號 |
| `master` | 是不是這個群組的總輸出。有些群組沒有總輸出 |
| `muted`、`soloed` | 靜音、獨奏 |
| `idle` | 程式目前沒有執行 |
| `missing` | 裝置或來源目前不在 |

- 任何一項改變都會重新排列。使用者正在拖曳推桿、輸入數值，或滑鼠停在推桿上時，主程式會延後到操作結束，這段時間收到的仍是原本的狀態。
- 沒有音量：音量一直在變，版面不能跟著跳動。推桿的外觀之後可以更換，大小只能依 `forms` 計算。

### 挑選推桿

`select(input)` 決定各群組顯示哪些推桿與順序，例如只顯示執行中的程式，或折疊後除了總輸出再留一支。沒有寫 `select`，或沒有列出的群組，展開時顯示全部，折疊時只顯示總輸出。

```js
select({ groups }) {
  const picked = {}
  for (const { id, folded, faders } of groups) {
    const running = faders.filter(({ master, idle }) => master || !idle)
    if (!folded && running.length > 0) picked[id] = running.map((fader) => fader.id)
  }
  return picked
}
```

- 傳入 `options`、`groups` 與 `shared`，內容和 `arrange` 的相同，但群組沒有 `forms`、`openForms` 與 `shown`：大小依挑選的結果計算，所以挑選時還不知道。
- 傳回群組的 `id` 對應推桿的 `id`，畫面依這個順序顯示。
- 只能列那個群組的 `faders` 裡有的，不可重複，至少一支。不符合的群組改用預設的，其他群組照用，並提示一次。
- 執行的順序固定是 `select`、計算 `forms`、`arrange`。`arrange` 與 `change` 的 `group.faders` 仍是全部，`group.shown` 是目前顯示的 `id`。
- 被藏起來的推桿由主程式在標題顯示數量，獨奏時亮出提示，並列在群組的右鍵選單；這時總輸出過載，標題的箭頭也會變紅。編輯版面時，使用者隱藏的推桿不交給排法，展開時接在最後面；它們不在 `shown` 裡，但大小已經算進 `forms`。
- 折疊後不只顯示總輸出時，推桿會用一般的樣子畫出名稱，也沒有 `line` 可以用。

### 執行兩次

高度要畫出來才知道，所以每次排列都執行兩次：

1. `natural.height` 是估計值。主程式依結果的寬度與 `form` 把群組畫出來。
2. 第一次選到的 `form` 的 `natural.height` 換成量到的高度，`min.height` 與 `max.height` 也跟著更新，再執行一次決定位置。其他 `form` 與 `openForms` 仍是估計值。

因此寬度與 `form` 不可以依高度決定，否則主程式會沿用第一次的，結果可能重疊。需要依內容多少決定欄數時，改用 `shown.length` (顯示的推桿數量) 估計。

- `x` 與 `y` 可以依高度改變，例如上面的群組變高後換到別的欄。
- 寬度也不要從 `x` 推算。例如把左邊與右邊的位置各自取整再相減，`x` 改變時寬度就會差 1px。先算出寬度並取整，再決定 `x`。

`select` 只在兩次之前執行一次。

### 分區

`arrange` 的結果可以加上 `sections`，把群組分成幾區。外框與標題由主程式畫：

```js
sections: [{ id: 'live', title: { en: 'Live', 'zh-TW': '直播' }, x: 0, y: 0, width: 600, height: 348 }]
```

- `id` 在同一個結果裡不重複。同一區每次都用相同的 `id`，移動時才會播放動畫。
- 上方 28px 是標題，群組放在標題下面。左右與下面建議留 `gap`；視窗很窄時左右不留，群組才不會小於 `min`。
- 每個群組要完全在一個區塊的標題下面，或完全在所有區塊外面。區塊之間不重疊，也不超出區域與 `height`。
- 按 Tab 移動焦點仍依輸出的順序，不依區塊的順序。

### 說明文字

排完後有一塊刻意空著的地方時，`arrange` 的結果可以加上 `note`，告訴使用者那裡可以做什麼。例如把折疊的群組都放在左側的排法，沒有展開的群組時，右邊是空的。沒有任何群組的 `foldable` 是 true 時，點了也不會展開，就不要寫：

```js
note: { text: { en: 'Click an output on the left to open it here', 'zh-TW': '點左側的輸出，展開到這裡' }, x: 240, y: 0, width: 460, height: 650 }
```

- 主程式在這個區域的正中央畫一段淡色文字，放不下時換行。沒有外框與背景，不能點，也不會成為焦點；螢幕閱讀器讀得到。
- `text` 至少要有英文，沒寫的語言改用英文。
- 寬高要大於 0，不超出區域與 `height`，也不和群組或區塊重疊。
- 排法量不到文字的大小，所以區域要留得比文字大：字級是 14px，一行高 21px。放不下時就不要寫。
- 內容比畫面高時會捲動。要一開始就看得到，就放在 `area.height` 以內。
- 不要改用沒有群組的 `sections`：它有外框與標題，看起來像空的群組。
- 不能移動與縮放的原因用 `locked`，見[編輯排法](layout-plugins-editing.md) 的「目前不能移動與縮放」。

### 自訂按鈕區

自訂按鈕區預設由主程式放在主畫面的下方。寫上 `pads: 'own'` 後改由排法決定位置，和群組一起捲動：

```js
pads: 'own',
arrange({ area, gap, pads, groups }) {
  // …排好群組，y 是下一列的位置
  if (!pads) return { height: y, boxes }
  return { height: y + pads.height, boxes, pads: { x: 0, y, width: area.width, height: pads.height } }
},
```

- `input.pads` 是 null 時不必傳回位置。編輯版面時，還沒有按鈕也要留位置，才能新增，所以不要用按鈕數量判斷。
- 寬高不小於 `input.pads`；區域比它窄時，寬度可以縮到區域的寬度。
- 不超出區域與 `height`，也不和群組、區塊或說明文字重疊。

### 結果的規則

- `boxes` 要有每個群組，不能多也不能少。
- 不重疊，不超出左右邊界，也不高過 `height`。
- 寬高不小於 `min`。區域比 `min.width` 還窄時，寬度可以縮到區域的寬度。
- 數字都是有限的。
- 有 `sections` 時，符合「分區」的規則；有 `note` 時，符合「說明文字」的規則；有 `pads` 時，符合「自訂按鈕區」的規則。

`arrange` 的結果不符合或拋出錯誤，或 `select`、`arrange` 其中一次超過 500 毫秒時，主程式改用自己的備用排法顯示並提示一次。`select` 拋出錯誤或傳回的內容不正確時，只有挑選改用預設的，仍使用原本的排法。排法停用、載入失敗，或顯示不了使用者要跳到的推桿時，也改用同一種備用排法；直向或橫向依 `look` 決定。使用者的設定與排法存的內容都不會改變。算太久的排法在重新載入畫面前不再執行。

