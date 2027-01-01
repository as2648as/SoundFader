# 寫一種推桿樣式

- 目的：從零建立一個提供推桿樣式的插件，並查樣式的接口與規則。
- 前置條件：Node.js 24.2 以上、Rust 1.101 以上與 SoundFader 的原始碼，建置與檢查指令會用到；執行過 `pnpm install`。會寫 Svelte 5 元件。
- 內容索引：
  - 「建立、檢查與加入」：從空的資料夾到在 SoundFader 裡使用。
  - 「說明的欄位」至「大小」：接口，包含完整與精簡兩種形式。
  - 「一定要遵守的規則」：不符合時會改用備用的樣式。
  - 「共用的元件」「不使用 Svelte」：選用的做法。

樣式決定推桿的外觀，有兩種形式：主畫面用的「完整」包含外框、名稱、數值與按鈕，清單等小空間用的「精簡」只有音量。每種形式是一個 Svelte 元件，加上需要的大小。拖曳、滾輪、鍵盤、輸入數值、選單與無障礙資訊都由主程式處理，元件只要把它們放到自己的元素上。

共同的規則：**樣式說明自己會什麼，不會的由主程式補上。** 至少提供一種形式就能使用。內建的樣式也用相同的方式寫成，在 `plugins/styles/`。

## 建立、檢查與加入

1. 建立資料夾，放進 `plugin.json`。各欄位見[插件開發](plugin-development.md)的「插件資料夾」。

   ```json
   {
     "id": "com.example.my-styles",
     "name": "My styles",
     "version": "0.1.0",
     "styles": "styles.js"
   }
   ```

2. 加上元件 `Simple.svelte`。`<SoundFader 原始碼>` 換成原始碼的路徑：

   ```svelte
   <script lang="ts">
     import type { FaderStyleProps } from '<SoundFader 原始碼>/ui/style-plugins/api.ts'

     let { channel, controls, meter }: FaderStyleProps = $props()

     const isTitled = $derived(!channel.horizontal || channel.place === 'single' || channel.place === 'group')
   </script>

   <div class={['simple', { horizontal: channel.horizontal, overload: channel.overload }]}>
     {#if isTitled}<div class="title" {@attach controls.title}>{channel.title}</div>{/if}
     <div class="level" {@attach controls.level}>{channel.level}</div>
     <div class="fader" {@attach controls.fader}>
       <span class="cover" {@attach meter.cover}></span>
       <span class="mark" style:--at={channel.position}></span>
     </div>
     {#if channel.hasMute}<button class={{ on: channel.muted }} {@attach controls.mute}>M</button>{/if}
     {#if channel.hasSolo}<button class={{ on: channel.soloed }} {@attach controls.solo}>S</button>{/if}
   </div>

   <style>
     .simple {
       display: flex;
       flex-direction: column;
       gap: 4px;
       border: 1px solid var(--line);
       text-align: center;
     }

     .horizontal {
       flex-direction: row;
       align-items: center;
     }

     .overload {
       color: var(--hot);
     }

     .title {
       flex: none;
       overflow: hidden;
       text-overflow: ellipsis;
       white-space: nowrap;
     }

     .horizontal .title {
       width: 60px;
     }

     .level {
       flex: none;
       min-width: 44px;
     }

     .fader {
       position: relative;
       flex: 1;
       min-width: 40px;
       min-height: 30px;
       background: #1fae8f;
     }

     .cover {
       position: absolute;
       inset: 0;
       background: var(--groove);
     }

     .mark {
       position: absolute;
       inset: auto 0 calc(var(--at) * 100%);
       height: 3px;
       background: var(--channel);
     }

     .horizontal .mark {
       inset: 0 auto 0 calc(var(--at) * 100%);
       width: 3px;
       height: auto;
     }

     button {
       flex: none;
       min-width: 26px;
       min-height: 26px;
       padding: 0;
     }

     .on {
       background: var(--hot);
     }
   </style>
   ```

3. 加上 `styles.ts`，用 `export default` 匯出樣式的陣列，最多 32 種：

   ```ts
   import type { FaderStyle } from '<SoundFader 原始碼>/ui/style-plugins/api.ts'
   import Simple from './Simple.svelte'

   export default [
     {
       api: 1,
       id: 'simple',
       name: { en: 'Simple', 'zh-TW': '簡單', 'zh-CN': '简单', ja: 'シンプル' },
       solo: 'button',
       full: {
         size: ({ horizontal }) => (horizontal ? { min: [220, 40], natural: [320, 40] } : { min: [60, 200], natural: [90, 260] }),
         component: Simple,
       },
     },
   ] satisfies FaderStyle[]
   ```

4. 在 SoundFader 的 repo 打包，再檢查並修正列出的問題：

   ```sh
   pnpm build:styles <插件資料夾>
   pnpm check:plugin <插件資料夾>
   ```

   - 打包會把 `styles.ts`、元件、CSS 與 Svelte 放進 `plugin.json` 寫的 `styles.js`，資料夾裡不需要其他套件。
   - 檢查用電腦已有的 Edge 或 WebView2 實際畫出來，內容見「檢查的項目」。
   - 完成後的結果：顯示「結果：樣式可以使用」。

5. 在 SoundFader 的「設定 → 加入插件」選擇這個資料夾並啟用，再從設定的「樣式」或右下角的排法面板選用。單獨替一支推桿指定時，在編輯版面的側欄選擇。
   - 修改後要重新打包、停用插件，再重新加入。

同一個插件可以同時提供裝置、排法、樣式與小工具，做法見[插件開發](plugin-development.md)的「同時提供好幾種能力」。其中一種失敗時，另外的照常使用。

## 說明的欄位

| 欄位 | 內容 |
|---|---|
| `api` | 一定要寫，目前是 1 |
| `id` | 小寫英數與連字號，最多 32 個字，在同一個插件裡不重複。存檔用「插件的 `id`/樣式的 `id`」找回樣式與選項，兩者發布後都不可更改 |
| `name` | 至少要有英文，其他語言沒寫時改用英文 |
| `options` | 選項，寫法見[插件設定頁參考](plugin-page.md)的「設定」，另外可以寫 `preview`。沒有選項時不寫 |
| `icon` | 34 x 22 的 SVG path，畫成填滿的圖形，顯示在樣式頁。沒寫時用共用的圖 |
| `previews` | 樣式頁的預覽可以切換的狀態，見「預覽的狀態」。沒寫時只有「正常」 |
| `solo` | 一定要寫：`button` 有獨奏按鈕，`none` 不支援，見「完整與精簡」 |
| `full` | 完整形式：`{ size, component }` |
| `compact` | 精簡形式：`{ size, component }`。`full` 與 `compact` 至少要有一種 |

- 狀態特效 (完整、簡約、關) 有共用的定義：從 `ui/style-plugins/kit/effects.ts` 匯入 `EFFECTS` 放進 `options`。使用者改它時，預覽要切換到靜音與過載，所以同時把 `ALERTS` 放進 `previews`。
- 推桿標題 (名稱、圖示或兩者) 也是樣式的選項：從 `ui/style-plugins/kit/title.ts` 匯入 `TITLE` 放進 `options`。主程式依它決定 `channel.titleStyle`，所以代號固定是 `title`。沒有這個選項時，插件提供圖示的推桿顯示圖示與名稱，其他只顯示名稱。
- 選項由使用同一種樣式的推桿共用，每種樣式各記一份。
- 第一次換到這種樣式時，主程式會沿用切換前那一種代號 (`id`) 相同、而且這裡接受的值，其他用預設值；用過的恢復上次的選項。所以**代號相同代表意思相同**，意思不同時換一個代號。內建的代號：`title` 推桿標題、`channels` 音量表聲道、`cap` 推桿帽、`ticks` 顯示刻度、`effects` 狀態特效。

### 完整與精簡

| | 完整 (`full`) | 精簡 (`compact`) |
|---|---|---|
| 用在 | 主畫面的每一支推桿，直向與橫向 | 清單的一列等小空間，通常是總輸出 |
| 一定要有 | 名稱、數值與操作區；`channel.hasMute` 時還有靜音，`channel.hasSolo` 時還有獨奏 | 操作區，並看得出靜音 |
| 由誰負責其他部分 | 樣式 | 排法：名稱、靜音按鈕、選單與獨奏的標示 |
| `size` | 函式，見「大小」 | 固定的 `{ min, natural }`，`min` 不能超過 64 x 28 |

樣式不會的由主程式補上：

- 沒有精簡：用主程式的小旋鈕。要用同一個小旋鈕並放進自己的樣式時，匯入 `ui/style-plugins/kit/small-knob.ts` 的 `SMALL_KNOB`。
- 沒有完整：主畫面用主程式的基本樣式，樣式頁標示「只有精簡」。
- 獨奏是 `none`：獨奏仍可以從右鍵選單使用。獨奏中的推桿由主程式在右上角標出 S，按下就解除。`channel.hasSolo` 固定是 false。

### 預覽的狀態

樣式頁用一支推桿和它的總輸出預覽目前的樣式，使用者可以換成別支。除了「正常」以外要能看哪些狀態，由樣式宣告：

```ts
previews: [
  { key: 'loud', name: { en: 'Overload', 'zh-TW': '過載' }, master: { sound: 3 } },
],
options: [
  { id: 'glow', name: { en: 'Glow' }, type: 'switch', default: true, preview: 'loud' },
],
```

- `fader` 與 `master` 只寫要改變的部分：`muted`、`soloed`、`disabled`、`idle`、`absent`、`db` 與 `sound`。沒寫 `muted` 與 `soloed` 時是關閉，其他照選到的推桿。
- `db` 是推桿的音量，單位 dB；`sound` 是音量表的電平，單位 dBFS。
- `sound` 大於 0 就是過載，剛好 0 不算；沒寫時沒有聲音。「正常」用即時的電平。
- 每個狀態都要有 `key` 與至少有英文的 `name`。`key` 只能用小寫英數與連字號，最多 32 個字，在同一種樣式裡不重複。
- 選項的 `preview` 是改變它時要切換到哪個狀態，內容是 `previews` 的 `key`，一定要找得到。
- 預覽不會改變真的音量。

## 元件收到的內容

型別與每個欄位的說明在 `ui/style-plugins/api.ts`，只有型別，用 `import type` 匯入。

| 內容 | 用途 |
|---|---|
| `channel` | 目前的狀態：名稱、顏色、位置、刻度、已格式化的 dB，以及靜音、獨奏、過載、停用等。只能讀取，改變時元件自動更新 |
| `controls` | 操作：`title`、`level`、`fader`、`mute`、`solo`，用 `{@attach controls.fader}` 放到元素上 |
| `meter` | 即時的電平 |
| `options` | 目前的選項，已經補上預設值 |

### 操作

- `fader`：拖曳、滾輪、鍵盤與雙擊。整段行程是元素扣掉 `padding` 的長度；長度和元素無關時，例如旋鈕，在元素的 CSS 寫 `--drag-length: 160px`，這時往上或往右拖都是變大。
- `level`：元素裡只放 `channel.level` 的文字。主程式換成輸入框，沿用元素的字型、顏色與對齊；要限制寬度時寫 `--level-width`。
- `title`：開啟選單，編輯版面時改成選取。插件讓推桿換到別的輸出時，也從這裡開始拖曳。
- 編輯版面時，除了 `title` 以外的操作都沒有作用，主程式會處理；`channel.disabled` 不變，音量也照常更新，所以外觀維持平常的樣子。
- `mute`、`solo`：用 `<button>`。依 `channel.hasMute` 與 `channel.hasSolo` 決定要不要畫。

### 音量表

電平每秒最多更新 30 次，直接改元素，不經過 Svelte：

- `meter.cover`：蓋住沒有聲音的部分。先把整條音量表畫好，再用蓋滿它的元素遮住，主程式會縮放遮住的元素。
- `meter.peak`：移到最高點的峰值線。
- `meter.watch((level, element) => …)`：自己決定要改什麼，`level` 是 0 到 1。
- `meter.animate((time, element) => …)`：持續變化的效果。收到 `null` 時恢復原狀。
- `meter.of({ lane, scale })`：單一聲道的電平。`channel.lanes` 是要分開畫的聲道。
  - `scale` 沒寫時用推桿的刻度，-6 dBFS 的電平和設在 -6 dB 的推桿一樣高。內建的音量表都用這種刻度，同一個聲音的比例才會一致。
  - 寫 `linear` 是 -60 到 0 dBFS 平均分配。

## 放在哪裡

`channel.horizontal` 是橫向的一列，否則是直向的一支。`channel.place` 是空間的種類：

| `place` | 位置 |
|---|---|
| `single` | 只看一個輸出，空間最大 |
| `group` | 群組並列的排法 |
| `folded` | 折疊後只剩總輸出的群組。橫向時名稱已經在群組標題，不必再畫 |
| `line` | 更矮的一行，只有橫向，其他和 `folded` 相同 |
| `compact` | 精簡形式。`channel.horizontal` 固定是 true |

依寬度改變排列時，用主程式的容器：

- `@container content`：只看一個輸出時的內容區。
- `@container card`：群組並列時的一個群組。
- `@container panel (height < 520px)`：視窗很矮。

主程式提供的 CSS 變數：

| 變數 | 內容 |
|---|---|
| `--channel` | 這支推桿的顏色 |
| `--panel`、`--raise`、`--groove`、`--line` | 外框底色、較亮的底色、凹槽與框線 |
| `--text`、`--dim` | 文字與次要文字 |
| `--meter-colors` | 音量表由小到大的漸層顏色，例如 `linear-gradient(0deg, var(--meter-colors))`。只適用和推桿相同的刻度 |
| `--live`、`--hot`、`--solo` | 輔助色、過載與靜音、獨奏 |
| `--title-column` | 橫向時各列共用的名稱寬度 |
| `--fader-min`、`--fader-height`、`--fader-flex` | 直向時操作區的最小高度、使用者固定的高度，以及能不能拉高 |

`--meter-colors` 在 -10 dBFS 以下是綠色、-6 到 -1 dBFS 黃色、0 dBFS 以上紅色。
顏色只表示離滿刻度多近，有沒有過載要看 `channel.overload`：剛好 0 dBFS 是紅色，但不是過載。

## 大小

完整形式的 `size(shape)` 傳回 `{ min: [寬, 高], natural: [寬, 高] }`，主程式加上間距與群組標題後交給排法。

- `min`：再小就不能操作。`natural`：所有內容都完整顯示。
- 每個數字都要在 20 到 1000 之間，`natural` 不能比 `min` 小，精簡形式也一樣。不符合時整個檔案的樣式都不能載入。
- 只能依 `shape` 計算：`horizontal`、`place`、`master` (總輸出)、`iconOnly` (只顯示圖示)、`fixed` (使用者固定的推桿高度，沒有時是 null)、`titleWidth` (橫向的名稱欄多寬) 與 `soloSpace` (橫向的每一列要不要留獨奏按鈕的位置)。
- 橫向的 `natural` 寬度要加上 `titleWidth`，名稱才會完整顯示。
- 直條的操作長度建議至少 110 px，`min` 要放得下，可以用 `ui/style-plugins/kit/bar-size.ts` 的 `SHORTEST_FADER`。比較短的樣式，例如旋鈕，用 `--drag-length` 指定拖曳的距離。
- 直向時高度的 `min` 比 `natural` 小，主程式就會依空間拉高或縮短。兩者相同時高度固定：和會拉長的放在同一組時靠下對齊，同一組全部固定時整排上下置中。
- 直向的寬度由主程式決定，不一定是 `natural`：空間不足時縮到 `min`，使用者把推桿固定得比較寬時也可能超過 `natural`。外框要填滿主程式給的寬度，用容器查詢改變內容。
- 高度固定的樣式，內容可以跟著寬度變高或變矮，例如旋鈕；主程式會量實際的高度，`size` 寫通常寬度時的高度就好。
- 橫向的寬度一定會填滿群組。

## 一定要遵守的規則

元件出現後主程式會檢查，版面排好後仍不合格就改用備用的樣式並提示使用者，設定保留：

- 完整形式：`title`、`level`、`fader` 都要放上並看得見，`mute` 在 `channel.hasMute` 時、`solo` 在 `channel.hasSolo` 時放上。
  - 例外：橫向折疊時不必有名稱。橫向的一列在 220px 以下時，可以收起數值與獨奏。
- 精簡形式：`fader` 要放上並看得見。
- 操作區與按鈕不小於 20 x 20 px。
- 不能拋出錯誤。

以下也要遵守，大部分由檢查指令確認，內容見「檢查的項目」：

- 過載與靜音不論選項為何都看得出來；精簡形式只檢查靜音。
- 狀態只從 `channel` 讀取，不要用主程式加在元素上的屬性 (例如 `aria-pressed`) 寫 CSS，因為 Svelte 編譯時看不到它們，會刪掉那些樣式。
- 音量更新時只改 `transform`、`opacity` 等不影響版面的內容。
- 持續的效果用 `meter.animate`，不用 CSS 的無限動畫，否則會多用好幾倍的 CPU。
- 樣式用元件的 `<style>` 或 `style:` 指令。執行時加入的 `<style>` 會被安全政策擋下。
- 移除後不留下元素與樣式表。

只匯入型別、`svelte` 與 `ui/style-plugins/kit/` 的內容，不要匯入主程式的其他檔案。

### 執行的方式

- 樣式在 SoundFader 的畫面裡執行，能做的事和 SoundFader 相同，因此使用者啟用前會看到提醒。
- 讓畫面停住時的處理和排法相同，見 `docs/layout-plugins.md` 的「執行的方式」。
- 使用自己打包的 Svelte，所以 SoundFader 更新 Svelte 不影響已經發布的插件。

## 檢查的項目

`pnpm check:plugin <插件資料夾>` 對每一種樣式檢查：

- 每個位置，以及逐一改變每個選項 (不測組合)：必要的元素都看得到、夠大，不超出也不互相蓋住。
- 長名稱與四種語言：不超出。
- 過載與靜音：每一種選項都看得出差別。
- 停用、沒有綁定、沒有靜音與改變方向：沒有錯誤。
- 沒有使用 CSS 的無限動畫；系統關閉動畫時沒有持續變化與轉場。
- 音量改變時不會每次都重新計算版面。
- 移除後不留下樣式表與 `<head>` 裡的元素。計時器與監聽檢查不到，要自己確認。

每一項超過 60 秒沒有結果就停止，並說明停在哪一項。

## 共用的元件

`ui/style-plugins/kit/` 的內容會一起打包：

| 檔案 | 內容 |
|---|---|
| `Title.svelte` | 名稱與圖示，包含標題設定、空間不足時只留圖示與兩行高 |
| `Meter.svelte` | 綠、黃、紅漸層的音量表，可以分成各聲道 |
| `title.ts` | 推桿標題的選項 `TITLE` |
| `effects.ts` | 狀態特效的選項 `EFFECTS` 與它的預覽狀態 `ALERTS`，以及靜音鈕明暗 `breathe` 與跟著聲音變亮 `glow` |
| `bar-size.ts` | 內建直條的 `size` |
| `Dial.svelte` | 旋鈕，直徑是 CSS 變數 `--dial`，放不下時縮到外層的寬度，高度跟著直徑 |
| `small-knob.ts` | 精簡形式的小旋鈕 `SMALL_KNOB` |

不使用 `Title.svelte` 時，要自己依 `channel.titleStyle` 與 `channel.icon` 決定顯示圖示或名稱。

## 不使用 Svelte

主程式只認得打包後的模組，所以也可以自己寫：把 `full` 與 `compact` 裡的 `component` 換成 `mount(target, props, onerror)`，傳回 `{ update({ channel, options }), unmount() }`。

- `controls.fader(element)`、`meter.cover(element)`、`meter.watch(…)(element)` 等直接傳入元素，傳回的函式用來移除。`unmount` 時要全部呼叫，否則移除後仍會繼續更新。
- `update` 返回時畫面要已經更新。
- 樣式表用 `document.adoptedStyleSheets` 加入，`unmount` 時移除。

型別是 `api.ts` 的 `ReadyStyle`。

## 內建樣式

內建樣式和外部的寫法相同，放在這個 repo 的 `plugins/styles/`：

1. 建立 `plugins/styles/<代號>/`，寫好元件與大小，並加到 `plugins/styles/styles.ts` 的清單。
2. 執行 `pnpm check`。內建的每一種樣式都會做合格測試，並比對每一種操作的結果。
3. 排法面板與樣式頁多一個選擇，基準圖要重新產生，做法見[開發說明](development.md)的「介面」。
