# 插件設定頁參考

- 目的：查插件怎麼提供自己的設定頁，包括要顯示的資訊、可以調整的設定與自己的視窗。
- 內容索引：
  - 「頁面的內容」：每一部分顯示在哪裡。
  - 「資訊」：`info` 的欄位，以及顯示在主畫面的摘要。
  - 「設定」：`settings` 的欄位與每一種類型。
  - 「套用設定」：`configure` 的時機、內容與拒絕的方式。
  - 「插件視窗」：需要特殊畫面時的做法。

每個插件在設定中各有一頁，畫面一律由 SoundFader 產生。不接受 HTML 或程式碼，因為插件出錯或有惡意時會影響整個面板。

名稱與說明都可以直接寫文字，或用語言檔的代號，寫法見 [plugin-catalog.md](plugin-catalog.md)「文字」。完整範例在 `plugins/demo/`。

## 頁面的內容

由上到下：

| 部分 | 來源 |
|---|---|
| 名稱、版本與正在控制的軟體 | `plugin.json` 與 `info` 的 `software` |
| 啟用、離線的原因 | SoundFader 與 `status` |
| 排法與樣式在哪一頁選 | `plugin.json` 的 `layouts` 與 `styles` |
| 設定、切分與插件視窗 | `settings` |
| 狀態，收合時顯示摘要的 `value` 或第一列的值 | `info` 裡沒有標題的段落 |
| 其他清單，例如各裝置的狀態，可以展開 | `info` 裡有標題的段落 |
| 狀態列的小工具 | `info` 的 `summary` 與插件提供的小工具 |
| 已隱藏的群組、推桿與項目，可以展開 | SoundFader |

每一項都是同一種列：左邊是名稱與說明，右邊是一個控制項。大小、間距與對齊由 SoundFader 決定，插件只提供名稱、說明與種類。

- 沒有送出 `info` 與 `settings` 時，只有其他部分。
- 插件沒有執行時，不顯示它提供的內容。

## 資訊

```json
{
  "software": "Mixer 2.0",
  "summary": { "name": { "key": "info.summary" }, "value": "48 kHz · 1.3 ms" },
  "sections": [
    { "rows": [{ "name": { "key": "info.sampleRate" }, "value": "48 kHz" }], "note": { "key": "info.note" } },
    {
      "title": { "key": "info.outputs" },
      "rows": [{ "name": "Speakers", "note": "Slot 1", "value": { "key": "info.running" }, "detail": "0 ms" }]
    }
  ]
}
```

- 用 `info` 通知送出，每次都是全部的內容。內容改變時再送，不要定時重送。
- 名稱下方的小字用 `rows` 的 `note`，值下方的小字用 `detail`。
- 整段的說明用段落的 `note`，顯示在最後。
- 離線時不會自動清空，由插件決定要送出空的值或保留。
- `summary`：顯示在狀態列的一小段內容，要很短。它是代號固定為 `summary` 的小工具，使用者可以關掉。
  - `name` 是小工具的名稱，例如「取樣率與延遲」；`value` 是顯示的內容。
  - `icon`：16 x 16 的 SVG path，用線條畫。
  - `note`：滑鼠指著時的說明，沒寫時用插件名稱與 `name`。
  - `action`：按下時執行自己的指令或選項，格式和提醒的按鈕相同，見[插件清單參考](plugin-catalog.md) 的「提醒」。不能用要按住的指令；編輯版面時沒有作用。
  - `hidden`：`true` 是預設不顯示；使用者選過要不要顯示之後，以使用者的為準。
  - 想自己畫內容時，改寫[狀態列小工具](widget-plugins.md)。

## 設定

```json
{
  "groups": [
    { "fields": [{ "id": "fast", "name": "Fast mode", "type": "switch", "default": false }] },
    {
      "title": "Connection",
      "button": "Connection…",
      "fields": [{ "id": "port", "name": "Port", "type": "number", "default": 8000, "min": 1, "max": 65535 }]
    }
  ],
  "window": "showWindow"
}
```

- 用 `settings` 通知送出，每次都是全部的欄位。離線時也要送，使用者才能更改連線設定。
- `button`：整組收在按鈕裡，用對話框填寫，按「套用」才一次送出。這時一定要寫 `title`，它是這一列與對話框的標題，說明自動列出每個欄位目前的值，例如「連接埠 6980」。
  - 沒寫時直接列在頁面上，改了就送出。有 `title` 時整組放在同一張卡片。
  - 切分 (`split`) 不會收進按鈕，全部列在「切分聲音」這張卡片。
- 每個欄位都要有 `id`、`name`、`type` 與 `default`。排法、樣式與小工具的選項也用這種寫法，但不能用 `split`；`id` 不能重複，`when` 只能寫同一份宣告裡的其他選項，否則整個檔案不能載入：

| `type` | 其他欄位 | 值 |
|---|---|---|
| `switch` | 無 | `true`、`false` |
| `choice` | `items`：`{"id":"…","name":"…"}` 的清單 | 項目的 `id` |
| `number` | `min`、`max`；`step` 從 `min` 算起，預設 1；單位 `unit` | 數字；有 `auto` 時也可以是 `"auto"` |
| `text` | `maxLength`，預設 1000 | 文字 |
| `split` | `size`；`auto`，見「切分」。沒有 `default` | 使用者指定的段落，例如 `"1,2,3-4"` |

- 可以另外加上：
  - `note`：說明，顯示在名稱下方。
  - `when`：其他設定是這些值時才列出來，例如 `{"mode":"manual"}`。沒列出來的仍保留原本的值。
  - `number` 的 `auto`：開關或勾選框的文字，打開後值是 `"auto"`。
  - `choice` 項目的 `note`：選中時顯示在下方。
  - `choice` 項目的 `icon`：16 x 16 的 SVG path，用線條畫。在對話框與主畫面的面板並排成按鈕時，每一項都有就只顯示圖示，名稱改成提示；設定頁一律顯示名稱。
- 設定頁裡，不超過 3 個項目時並排成按鈕，其他用選單；對話框與主畫面的面板是 5 個。不超過 1000 格的數字另外有拉桿。

### 切分

`split` 把 1 到 `size` 切成幾段，例如把 8 個接孔分給幾個來源：

```json
{ "id": "jacks", "name": "Inputs", "type": "split", "size": 8, "auto": "1,3-4" }
```

- 段落由小到大，用逗號分隔，連續的寫 `頭-尾`，不能重疊。
- 值只有使用者指定的；沒有指定到的用 `auto`，兩者都沒有的不使用。
- `auto` 是插件判斷的結果，還沒判斷時不寫。
  - SoundFader 會存檔，之後每次用 `configure` 的 `learned` 送回：`{"values":{},"learned":{"jacks":"1,3-4"}}`。插件照它切，重新開啟後才不會改變。
  - 使用者指定過切法時，可以按「重新判斷」。這時全部的切分一起重設，`values` 與 `learned` 都沒有這些設定；插件重新判斷，再送一次 `settings`。
  - 欄位暫時不見時 (例如裝置停止)，SoundFader 會保留。

- 設定跟著 `id` 存檔，更新插件後同一個設定要用同一個代號。
- 存檔的值不再符合欄位時，設定頁顯示預設值。
- 不要用來存密碼。內容以明文存檔，取得檢視權限的 AI 工具也讀得到。

## 套用設定

SoundFader 用 `configure` 送出 `{"values":{"fast":true,"port":9000}}`：

- `initialize` 之後一定先送一次，之後使用者更改時再送。
- 每次都包含所有改過的設定，不是只有剛改的。沒寫的用預設值，不認得的略過。
- 使用者更改時，SoundFader 已經依欄位檢查過類型與範圍。啟動時的第一次沒有檢查。
- 接受後才會存檔。例外：重新判斷切分時會先忘掉原本的切法，插件拒絕也不會找回。
- 不能接受時，回覆錯誤並附上原因，寫法見 [plugin-protocol.md](plugin-protocol.md)「錯誤」。
  - 維持原本的設定，不能只套用一部分。原因會顯示給使用者。
  - 啟動時的第一次就不能接受時，改用預設值。設定頁會說明目前使用預設值。

## 插件視窗

需要自訂畫面時，在 `settings` 的 `window` 寫一個指令代號，設定頁就會出現「插件自己的視窗」。

1. 按下後 SoundFader 用 `run` 送出這個指令，不必列在 `list` 的 `commands`。
2. 插件在自己的程序開啟視窗，並馬上回覆，不能等視窗關閉。
3. SoundFader 會先允許插件的視窗移到最上層。已經開著時，不要再開第二個。
