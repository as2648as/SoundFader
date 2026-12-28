# 插件清單參考

- 目的：查 `list` 與 `resolve` 能描述的內容，以及文字、圖示與提醒的寫法。
- 內容索引：
  - 「清單」：`list` 有哪些陣列，代號怎麼取。
  - 「群組」「推桿」「路由」：主要內容。
  - 「選項、開關與指令」：額外功能。
  - 「文字」「圖示」「提醒」：顯示給使用者的內容。

訊息的傳輸與時機見 [plugin-protocol.md](plugin-protocol.md)。

## 清單

| 陣列 | 內容 |
|---|---|
| `groups`、`faders` | 群組，以及自動列出的推桿 |
| `sources` | 可以接到群組的來源，不支援路由時不用寫 |
| `switches`、`options`、`commands` | 和推桿無關的開關、從幾個項目選一個、執行一次的動作 |

- 用不到的陣列可以不寫；陣列的順序就是預設的顯示順序。
- 代號由插件決定，SoundFader 不解讀內容。
- 使用者的設定跟著代號保存，所以重新啟動後，同一個東西要用同一個代號。

## 群組

```json
{
  "id": "speakers",
  "name": "Speakers",
  "master": { "by": "plugin", "volume": "speakers.volume", "mute": "speakers.mute", "range": { "max": 0 } },
  "meters": ["speakers.left", "speakers.right"],
  "systemDevice": { "id": "{0.0.0.00000000}.{…}", "direction": "playback" }
}
```

除了 `id` 與 `name` 都可以不寫，沒寫就不顯示：

- `master`：總音量與總靜音。軟體沒有這個功能時寫 `{"by":"host"}`，由 SoundFader 計算。
- `meters`：整組的電平，每個聲道一個，全部列出，順序和 `channels` 相同。
  - 合併的音量表顯示最大聲的聲道；分開時只畫底下的推桿用到的；沒有 `channels` 時，依電平最多的推桿決定畫幾個。
- `channels`：可以接收來源的聲道，見「路由」。
- `systemDevice`：對應的 Windows 裝置，`direction` 是 `playback` 或 `recording`。其他插件可以藉此補上選項。
  - SoundFader 只比對 `id`；同一個裝置出現在多個群組時，選項顯示同一個值。
- `icon`：切換輸出的清單與總推桿共用；使用者另選圖示時以使用者的為準，都沒有時顯示喇叭。
- `availability`、`whenAbsent`、`hidden`：和推桿相同。

## 推桿

```json
{
  "id": "chrome",
  "group": "speakers",
  "name": "Chrome",
  "icon": "chrome-1",
  "range": { "min": "-inf", "max": 0 },
  "volumes": ["chrome.volume"],
  "mutes": ["chrome.mute"],
  "meters": ["chrome.left", "chrome.right"],
  "availability": "idle",
  "whenAbsent": "unlisted",
  "identity": "chrome.exe"
}
```

- `id`：不要包含群組名稱，推桿換群組時才能保留使用者的設定。
- `range`：`min` 沒寫時是 `"-inf"`。
- `volumes`、`mutes`：可以有多個，例如左右聲道；推桿會一起移動並保留差距。
- `availability`：`active` 使用中 (預設)、`idle` 閒置、`absent` 不存在。改變時用 `state` 回報，不必送 `changed`。
- `whenAbsent`：不存在或從清單消失時，`placeholder` 顯示虛線框 (預設)，`unlisted` 不列出。
- `hidden`：預設隱藏；使用者選過之後以使用者的為準。
- `identity`：值相同的推桿視為同一項，一起隱藏與重新顯示。

## 路由

軟體能把任意來源接到任意輸出時，不要列出所有組合：

1. 提供 `sources`，並在群組寫出 `channels`；兩者的聲道都是 `{"id":"…","name":"…"}`。
   - 來源可以另外提供 `meters`：接到群組之前的電平，每個聲道一個，順序和 `channels` 相同。
   - 用途是新增推桿時顯示哪個來源有聲音。沒寫代表沒有電平。
   - 和其他電平一樣，`watch` 指定時才查詢與回報。
2. 使用者選好後，收到 `resolve`：`{"source":"…","group":"…"}`，可能另附聲道對應 `channels`。
3. 回傳推桿，並在 `missing` 列出軟體裡還不存在的項目。同樣的路由要回傳同一個推桿代號。
   - 裝置不在時，推桿的 `availability` 寫 `absent`，`missing` 留空，不能當成還沒接通。
   - 裝置回來時送 `changed`，SoundFader 才會再查哪些路由已經接通。

## 選項、開關與指令

```json
{
  "id": "speakers.effect",
  "name": { "key": "option.effect" },
  "scope": { "type": "group", "id": "speakers" },
  "items": [
    { "id": "off", "name": { "key": "effect.off" }, "off": true },
    { "id": "hall", "name": { "key": "effect.hall" }, "shortName": { "key": "effect.hall.short" } }
  ],
  "inTitle": true
}
```

- `scope`：屬於誰，`plugin` (預設)、`group`、`fader` 或 `systemDevice`；後三者要加上 `id`。
- `moves`：改變後推桿會換到另一組；確定移動後送出 `changed`。
- `onReturn`：推桿、群組或裝置消失後再次出現時，SoundFader 怎麼處理使用者選過的項目。
  - `leave` (預設)：不處理，以讀回的值為準，不覆蓋使用者在系統或軟體內的更改。
  - `reapply`：和讀回的值不同時，用 `set` 重新套用。適合軟體自己不會記住的設定。
  - 例外：屬於整個插件的選項不會消失，不能用 `reapply`。
- `inTitle`：直接顯示在群組標題。
  - 項目的 `shortName`：標題空間小，名稱很長時提供短的；選單與提示仍用 `name`。
  - 項目的 `off`：代表關閉，最多一項；選到它時標題顯示選項的名稱。
- `shortName`：顯示在群組標題的短名稱，沒寫時用 `name`。提示與選單一律用 `name`。
- `symbol`：標題與選單的小圖示，群組很窄時標題只留圖示。
  - `check` 是綠色打勾，`phone` 是藍色電話，`spatial` 是環繞音效；不認得的不顯示，標題改留文字。
- `risky`：有風險，要再按一次確認；指令也可以使用。
- 項目的 `systemDevice`：這一項代表的 Windows 裝置識別碼，可以不寫。例如「Windows 預設輸出」列出所有裝置。
  - SoundFader 會在對應同一個裝置的群組顯示「目前是這一項」或「改選這一項」，其他插件的群組也一樣。
  - 裝置移除時，項目要跟著移除並送出 `changed`。
- 開關與指令只有 `id` 與 `name`；項目代號不能是 `-inf`。

## 文字

- 軟體裡本來就有的名稱，例如程式與裝置，直接寫文字：`"Chrome"`。
- 其他文字寫代號與參數，句子放在 `locales/<語言>.json`，參數寫成 `{max}`：
  - 訊息：`{"key":"notice.limited","args":{"max":0}}`
  - 語言檔：`{"notice.limited":"Cannot go above {max} dB"}`
- 依序使用介面語言、插件的預設語言、文字代號本身。
- 至少要有 `en.json`。SoundFader 支援 `en`、`zh-TW`、`zh-CN`、`ja`。
- 數字直接傳數字，不要先轉成文字。一律當成純文字顯示，不支援 HTML。

## 圖示

- 清單只寫代號。SoundFader 需要時才用 `icon` 取得內容，並依代號保存；圖示更新時換一個代號。
- 接受 PNG 與 SVG，最大 256 KB；一律當成圖片顯示，SVG 裡的程式碼不會執行。

## 提醒

```json
{
  "id": "limited", "level": "warning", "title": { "key": "notice.title" },
  "items": [{ "title": { "key": "fader.music" }, "body": { "key": "notice.limited", "args": { "max": 0 } }, "target": { "type": "fader", "id": "music" } }],
  "buttons": [{ "label": { "key": "command.unlimit" }, "action": { "type": "command", "id": "unlimit" }, "primary": true }]
}
```

- `level` 是 `info` 或 `warning`。文字全部使用代號，不能直接寫句子；沒有項目時改用 `body`。
- 按鈕最多兩個，其中一個可設為主要，只能對應清單裡的指令或選項的某一項。
  - 選項的寫法：`{"type":"option","id":"…","item":"…"}`
- `scope` 是影響範圍，寫法和選項相同，沒寫時是整個插件。
- 同一個 `id` 再送一次會取代原本的內容。插件結束時，所有提醒自動收回。
