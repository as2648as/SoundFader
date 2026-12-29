# 寫一個狀態列小工具

- 目的：從零建立一個提供狀態列小工具的插件，並查小工具的欄位與規則。
- 前置條件：會寫 JavaScript。不需要安裝套件，也不需要打包。
- 步驟一覽：建立資料夾與 `plugin.json`、寫 `widgets.js`、加入 SoundFader。
- 完成後的結果：狀態列出現一個會自己走的時鐘。

小工具是狀態列上的一小塊提示或按鈕。它自己畫內容，資料、操作與現成零件都從 `host` 取得，和自己畫的排法是同一份接口。

- 插件只想顯示一小段文字時，不用寫小工具，回報 `summary` 就好，見[插件設定頁](plugin-page.md) 的「資訊」。

## 建立與加入

1. 建立資料夾，放進 `plugin.json`。各欄位見[插件開發](plugin-development.md) 的「插件資料夾」。

   ```json
   {
     "id": "com.example.clock",
     "name": "Clock",
     "version": "0.1.0",
     "widgets": "widgets.js"
   }
   ```

2. 加上 `widgets.js`，用 `export default` 匯出小工具的陣列，最多 32 個：

   ```js
   export default [
     {
       api: 1,
       id: 'clock',
       name: { en: 'Clock', 'zh-TW': '時鐘' },
       options: [{ key: 'seconds', label: { en: 'Seconds', 'zh-TW': '顯示秒' }, type: 'toggle', default: true }],
       mount(target, { host, options }) {
         const draw = () => ({ text: new Date().toTimeString().slice(0, options.seconds ? 8 : 5) })
         const chip = host.parts.chip(target, draw())
         const timer = setInterval(() => chip.update(draw()), 1000)
         return {
           update(props) {
             options = props.options
             chip.update(draw())
           },
           unmount: () => clearInterval(timer),
         }
       },
     },
   ]
   ```

3. 在 SoundFader 的「設定 → 加入插件」選擇這個資料夾並啟用。
   - 加入後立即顯示；要關掉時，在狀態列按右鍵，或到插件的頁面。
   - 修改後要停用插件，再重新加入。

同一個插件可以同時提供裝置、排法與樣式。其中一種失敗時，另外的照常使用。

## 小工具的欄位

型別在 `ui/widget-plugins/api.ts`，只有型別，用 `import type` 匯入。

| 欄位 | 內容 |
|---|---|
| `api` | 接口的版本，目前是 1 |
| `id` | 小寫英數與連字號，最多 32 個字，發布後不可更改 |
| `name` | 選單、「⋯」與插件頁顯示的名稱，至少要有英文 |
| `options` | 選項，使用者在插件頁修改；格式見[寫一種排法](layout-plugins.md) 的「排法的欄位」 |
| `mount` | 畫進 `target`，傳回 `update` 與 `unmount` |

- `target` 高 24 px，內容最寬 260 px，超出的部分看不到。
- `update` 在 `host` 的資料或選項改變時呼叫；時間等自己的內容用自己的計時器更新。
- `unmount` 在不再顯示時呼叫，自己加的計時器與監聽要在這裡清除。
- 關掉的小工具不會呼叫 `mount`，也不會使用 CPU。

## 現成的外觀

`host.parts.chip(target, 內容)` 畫出和其他小工具一致的圖示與文字，傳回 `update` 與 `destroy`。

| 內容 | 用途 |
|---|---|
| `icon` | 16 x 16 的 SVG path，用線條畫 |
| `text` | 文字 |
| `tip` | 滑鼠指著時的說明；只有圖示時一定要寫 |
| `state` | `notice` 用輔助色，`warning` 用黃色 |
| `action` | 按下時執行，格式和自訂按鈕的動作相同 |
| `popup` | 按下時在旁邊開啟一塊內容，由你畫進元素 |

```js
host.parts.chip(target, {
  text: 'Mic',
  tip: 'Mute the microphone',
  action: { type: 'mute', target: { type: 'faders', ids: [id] }, value: 'toggle' },
})

host.parts.chip(target, {
  text: 'Notes',
  popup(element) {
    element.textContent = 'Hello'
    return () => {} // 關閉時執行
  },
})
```

- 動作的格式見[給 AI 工具的操作說明](ai-operations.md) 的「動作」。
- `action` 與 `popup` 只能有一個，都沒有時不能按。
- 編輯版面時 `action` 沒有作用，和其他會改變聲音的操作相同。
- 自己畫的排法也可以用 `chip`。

## 可以用的資料與操作

`host` 的完整內容在 `ui/layout-plugins/view.ts`，常用的有：

| 內容 | 用途 |
|---|---|
| `language` | 目前的介面語言 |
| `groups`、`faders` | 輸出與推桿，包含音量、靜音與過載 |
| `run(動作)` | 執行一個動作 |
| `meter(推桿)` | 即時的音量，直接改元素 |
| `data`、`save(內容)` | 自己存的資料，最多 16 KB |
| `setOption(選項, 值)` | 改自己宣告的選項 |

## 放不下與出錯時

- 狀態列放不下時，從最後一個小工具開始收進「⋯」。
  - 收起來的照樣執行，打開時整塊移到清單裡。
- 拋出錯誤，或呼叫 `mount` 的第三個參數 `onerror` 時，只有這個小工具不顯示，並提示使用者一次。
  - 使用者在右鍵選單再打開它時重試。
- 讓畫面停住時的處理和排法相同，見 `docs/layout-plugins.md`「執行的方式」。
- 樣式用 `element.style` 設定。加入 `<style>` 或在 HTML 寫 `style` 屬性，會被安全政策擋下。
