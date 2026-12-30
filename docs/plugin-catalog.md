# 插件清單參考

- 目的：查 `list` 能描述的內容，以及文字、圖示與提醒的寫法。
- 內容索引：
  - 「清單」：`list` 有哪些陣列，代號怎麼取。
  - 「群組」「來源」「推桿」「路由」：主要內容。
  - 「選項、開關與指令」：額外功能，包含勾選要顯示的項目與狀態標示。
  - 「文字」「圖示」「提醒」：顯示給使用者的內容。

訊息的傳輸與時機見 [plugin-protocol.md](plugin-protocol.md)。

## 清單

| 陣列 | 內容 |
|---|---|
| `groups` | 群組，通常是輸出裝置 |
| `sources` | 聲音的來源，例如程式或輸入裝置 |
| `faders` | 推桿：一個來源在一個群組的音量與靜音 |
| `switches`、`options`、`commands` | 和推桿無關的開關、從幾個項目選一個、按鈕可以執行的動作 |

- 用不到的陣列可以不寫；陣列的順序就是預設的顯示順序。
- 代號由插件決定，SoundFader 不解讀內容。
- 使用者的設定跟著代號保存，所以重新啟動後，同一個東西要用同一個代號。

## 群組

```json
{
  "id": "speakers",
  "name": "Speakers",
  "icon": "speakers-1"
}
```

除了 `id` 與 `name` 都可以不寫：

- `routable`：使用者可以把來源接到這裡，沒寫是 `false`，見「路由」。
- `icon`：切換輸出的清單與總輸出共用；使用者另選圖示時以使用者的為準，都沒有時顯示喇叭。
- `availability`、`hidden`：和推桿相同。裝置移除後仍有程式指定到它時，可以繼續列出並寫 `absent`。

## 來源

```json
{ "id": "chrome.exe", "name": "Chrome", "icon": "chrome-1" }
```

- 名稱與圖示屬於來源，它在每個群組的推桿共用。使用者可以改整個來源的外觀，也可以只改一支推桿。
- `availability`：和推桿相同。來源不在時，它的推桿都不能操作，不必逐一回報。
- `routable`、`meters`：使用者可以把它接到群組，見「路由」。不支援路由時不用寫。

## 推桿

```json
{
  "id": "chrome@speakers",
  "group": "speakers",
  "source": "chrome.exe",
  "range": { "min": "-inf", "max": 0 },
  "volumes": ["chrome@speakers.volume"],
  "mutes": ["chrome@speakers.mute"],
  "meters": ["chrome@speakers.left", "chrome@speakers.right"],
  "availability": "idle"
}
```

- 群組與來源都相同就是同一支推桿，不能列出兩次。程式換到別的群組就是另一支，名稱與圖示不受影響。
- `id`：只用來回報狀態與指定選項屬於誰，可以包含群組。
- `range`：`min` 沒寫時是 `"-inf"`；整個沒寫時是 `-inf` 到 0 dB。
- `volumes`、`mutes`：可以有多個，例如左右聲道；推桿會一起移動並保留差距。沒有順序，也不必成對。
  - 只列目前接通的，增減時送 `changed`。項目改變時 SoundFader 只採用讀到的值，不會寫入。
  - 沒有 `mutes` 時不顯示靜音按鈕。其他推桿獨奏，或由 SoundFader 計算的總靜音開啟時，改成把音量設為 `range` 的下限。
  - 每個代號固定代表軟體裡的同一個位置，獨奏與按鈕才還原得到原本的位置。
- `availability`：由好到差，推桿取自己、來源與群組中最差的。改變時用 `state` 回報，不必送 `changed`。
  - `active`：使用中 (預設)。
  - `idle`：閒置，仍可調整。
  - `absent`：裝置或來源不在，不知道有沒有接通。顯示虛線框，等它回來。
  - `unlinked`：裝置都在，但軟體裡沒有這條路由。`volumes` 與 `mutes` 列出接通後會有的。使用者可以刪除或重新接通。
- `meters`：每一項畫成一條。
- 從清單消失代表沒有這支推桿，不會顯示；使用者的設定留著，再次出現時恢復。
- `hidden`：預設隱藏；使用者選過之後以使用者的為準。

### 總輸出

沒有寫 `source` 的推桿就是群組的總輸出，一個群組最多一支，沒有列出就沒有總輸出：

```json
{
  "id": "speakers.total",
  "group": "speakers",
  "range": { "max": 0 },
  "volumes": ["speakers.volume"],
  "mutes": ["speakers.mute"],
  "meters": ["speakers.left", "speakers.right"]
}
```

- 軟體沒有總音量時不寫 `volumes`，由 SoundFader 加到同一個群組的其他推桿；總靜音也一樣，兩者分開判斷。`volumes` 沒寫時不看 `range`。
- `meters` 只列有接線的聲道。
- 由 SoundFader 計算總靜音時，使用者可能在軟體裡一次靜音或解除整個群組。**一起發生的改變要放在同一則 `state`**，否則會被當成一支一支改變：
  - 一次讓好幾支靜音，而且整個群組都沒有聲音時，亮起的是總靜音。
  - 總靜音時有任何一支解除，總靜音就熄滅，仍然靜音的改成自己靜音。
  - 都不會寫入軟體。

## 路由

軟體能把任意來源接到任意輸出時，不要列出所有組合：

1. 在可以接的 `sources` 與 `groups` 寫 `"routable": true`。怎麼接由插件決定，例如單聲道接到左右兩邊。
   - 來源可以另外提供 `meters`：接到群組之前的電平，每個聲道一個。
     - 用途是新增推桿時顯示哪個來源有聲音。沒寫代表沒有電平；和其他電平一樣，`watch` 指定時才查詢與回報。
   - 裝置不在的來源與群組照常列出，`availability` 寫 `absent`，使用者才看得到原因。
2. 在 `faders` 列出軟體裡已經接通的路由，一個來源在一個群組一支。
   - 還在找的時候寫 `"searching": true`，找到新的或找完時送 `changed`。
3. `list` 的 `known` 是 SoundFader 已經有的推桿：`[{"group":"…","source":"…"}]`，包含使用者剛新增的。
   - 每一支都要列出目前的狀態，而且要先向軟體查過，不能用舊的結果，否則可能蓋掉使用者剛在軟體裡接好的音量。
   - 沒有接通時寫 `unlinked`，SoundFader 會依使用者的要求用 `"create": true` 建立。
   - 裝置不在時寫 `absent`，不能當成還沒接通。
4. 同樣的路由每次都用同一個推桿代號。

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

- `scope`：屬於誰，`plugin` (預設)、`group`、`source` 或 `fader`；後三者要加上 `id`，只能是自己清單裡的。
  - `source` 是這個來源在每個群組的推桿，例如程式的輸出裝置。
  - 屬於群組或推桿的，在它的右鍵選單是一列：左邊是選項名稱，右邊是目前的項目。選了才換成全部項目的清單。
  - 目前的項目不在時 (例如裝置已移除)，仍要列出並說明，使用者才看得出原因。
- `moves`：改變後推桿會換到另一組；確定移動後送出 `changed`。
  - 屬於來源的選項，使用者可以從選單選，也可以拖著推桿的名稱放到別的輸出，兩者都送出同樣的 `set`。要能拖曳，三項都要宣告：
    - 選項的 `scope` 是推桿的來源。
    - 選項的 `moves` 是 `true`。
    - 代表某個群組的項目寫上 `group`。拖曳時這些群組會標示出來，放在上面就等於選那一項。
  - 不代表特定群組的項目 (例如「跟隨預設」) 不寫 `group`，只能從選單選。
  - 等 `state` 回報這個選項的期間，推桿顯示等待中，最多 3 秒。沒有換成時回報原本的值，並附上 `reason` 說明，推桿留在原位。
  - 按鈕同時指定推桿的音量時，SoundFader 在推桿換到另一組後補送一次。音量項目用新位置的代號。
- `inTitle`：直接顯示在群組標題，按下就開啟這個選項的清單。
  - 項目的 `shortName`：標題空間小，名稱很長時提供短的；選單與提示仍用 `name`。
  - 項目的 `off`：代表關閉，最多一項；選到它時標題顯示選項的名稱。
- `shortName`：顯示在群組標題的短名稱，沒寫時用 `name`。提示與選單一律用 `name`。
- `icon`：標題與選單的小圖示代號，內容見「圖示」。群組很窄時標題只留圖示；沒有圖示的留文字。
  - 只取圖片的形狀，顏色跟著文字，所以背景要透明；大小約 14 x 14。
- `accent`：標題的標籤用強調的顏色，沒寫時用一般的顏色。同一個群組可能有好幾個標籤時，用來標示最重要的。
- `displaySet`：讓使用者勾選哪些項目要列在選單，見「勾選要顯示的項目」。
- 項目的 `note`：補充說明，顯示在勾選清單的名稱下方。
- 項目的 `mark`：嘗試後可能出現的狀態，見「項目的狀態標示」。
- `risky`：有風險，要再按一次確認；指令也可以使用。
- 項目的 `group`：這一項代表自己的哪個群組，可以不寫。例如「Windows 預設輸出」的每一項是一個裝置。
  - 那個群組會顯示「目前是這一項」或「改選這一項」。
  - 例外：屬於推桿又有 `moves` 的選項不顯示在群組，改為可以把那支推桿拖過去。屬於整個插件的照常顯示，有沒有 `moves` 都一樣，例如改變預設輸出後，跟著預設的程式一起換過去。
  - 裝置移除時，項目要跟著移除並送出 `changed`。
- 開關只有 `id` 與 `name`；項目代號不能是 `-inf`。
- 指令除了 `id`、`name` 與 `risky`，還可以寫：
  - `hold`：要按住才有作用，放開時會收到通知，例如對講。AI 與等待之後的步驟不能按住，所以不能執行。
  - `stateful`：會回報亮燈、還沒做完與倒數，見 [plugin-protocol.md](plugin-protocol.md)「指令的按法」。範例插件的「對講」兩個都有。

### 勾選要顯示的項目

```json
"displaySet": { "id": "formats", "label": { "key": "effect.choose" } }
```

- 這個選項的清單最後會多一項 `label`，選了在同一個選單換成勾選清單。沒寫 `displaySet` 時沒有這一項。
- 同一個插件裡 `id` 相同的選項共用一份勾選，代號相同的項目視為同一項；適合每個裝置各有一個、內容相同的選項。
- 項目的 `hidden`：預設不列在選單。使用者勾選過之後以使用者的為準。
- 使用中的項目一定會顯示。代表關閉 (`off`) 的項目一律顯示，也不列在勾選清單。

### 項目的狀態標示

```json
{
  "id": "hall", "name": { "key": "effect.hall" },
  "mark": { "label": { "key": "mark.license" }, "body": { "key": "mark.license.body" }, "command": "openStore" }
}
```

- 清單只描述標示的內容；實際標示與取消用 `state` 的 `marks`，見 [plugin-protocol.md](plugin-protocol.md)「插件送給 SoundFader」。
- `label` 顯示在名稱旁。`body` 是說明，選擇後沒有成功時顯示在項目下方。
- `command`：說明下方的按鈕，填 `commands` 裡的指令代號，文字是指令的名稱。沒有可以執行的指令時不寫。
- 標示後仍可選擇，每次選擇都會送出 `set`。

## 文字

- 軟體裡本來就有的名稱，例如程式與裝置，直接寫文字：`"Chrome"`。
- 其他文字寫代號與參數，句子放在 `locales/<語言>.json`，參數寫成 `{max}`：
  - 訊息：`{"key":"notice.limited","args":{"max":0}}`
  - 語言檔：`{"notice.limited":"Cannot go above {max} dB"}`
- 依序使用介面語言、插件的預設語言、文字代號本身。
- 名稱也可以直接寫出各種語言：`{"en":"Speakers","zh-TW":"喇叭"}`。至少要有 `en`，沒有寫的語言改用英文。
- 至少要有 `en.json`。SoundFader 支援 `en`、`zh-TW`、`zh-CN`、`ja`。
- 數字直接傳數字，不要先轉成文字。一律當成純文字顯示，不支援 HTML。

## 圖示

- 清單只寫代號。SoundFader 需要時才用 `icon` 取得內容，並依代號保存；圖示更新時換一個代號。
- 接受 PNG 與 SVG，最大 256 KB；一律當成圖片顯示，SVG 裡的程式碼不會執行。
- 群組、來源與選項都用同一種方式。

## 提醒

```json
{
  "id": "limited", "level": "warning", "title": { "key": "notice.title" },
  "items": [{ "title": { "key": "source.music" }, "body": { "key": "notice.limited", "args": { "max": 0 } }, "target": { "type": "source", "id": "music" } }],
  "buttons": [{ "label": { "key": "command.unlimit" }, "action": { "type": "command", "id": "unlimit" }, "primary": true }]
}
```

- `level` 是 `info` 或 `warning`。文字全部使用代號，不能直接寫句子；沒有項目時改用 `body`。
- 按鈕最多兩個，其中一個可設為主要，只能對應清單裡的指令或選項的某一項。
  - 選項的寫法：`{"type":"option","id":"…","item":"…"}`
- `scope` 是影響範圍，寫法和選項相同，沒寫時是整個插件。
- 同一個 `id` 再送一次會取代原本的內容。插件結束時，所有提醒自動收回。
