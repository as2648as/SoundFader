# 變更清單參考

- 目的：查 `preview_changes` 與 `apply_changes` 的 `ops` 可以放什麼，以及套用的結果。
- 內容索引：
  - 「格式」：每一項的寫法與代號。
  - 「套用的結果」：什麼時候算成功，以及沒有生效時怎麼看是哪幾項。
  - 「推桿與輸出」「按鈕」「快捷鍵」「選項與設定」：每個操作的參數。
  - 「功能」：按鈕按下時做什麼，以及可以直接用的例子。

`?` 代表可以省略。

## 格式

`ops` 依序執行，最多 200 項；其中一項不合法就全部不做。

```text
{"method": "pad.add", "params": {…}, "as"?: "代號"}
```

- `as` 替新增的東西取代號，後面的項目用 `"$代號"` 引用。
- 音量是增益，單位 dB：0 是原樣通過，不是最大聲。
  - 從 `"-inf"` 到推桿的上限 (`max_db`，沒列出時是 12)，四捨五入到 0.1；-60 以下當成沒有聲音。
- 沒寫的欄位不變；名稱、顏色、圖示寫 `null` 恢復預設。
- 同一批剛新增的推桿還沒接通，不能設定它的音量或靜音，但可以放進按鈕。

## 套用的結果

- `applied`：全部生效。音量、靜音與選項要等軟體確認，插件沒有回覆時最多等幾秒。
- 錯誤 `notApplied`：已經執行，但 `failed` 列出的沒有生效；其他的已經生效，可以用 `undo` 復原。
  - 格式是 `{"op"?, "id", "error", "message"}`。`op` 是第幾項，從 0 開始，復原時沒有；`id` 是推桿、輸出、選項或開關。
  - `error` 是 `failed`：軟體沒有照設定改變，`message` 有原因。同樣的內容再試一次通常也不行。
  - `error` 是 `offline`：軟體離線，或插件沒有回覆而重新啟動。等 `get_state` 的 `software` 恢復 `connected` 再試。
  - `error` 是 `held`：使用者正在拖曳同一項。`error` 是 `conflict`：確認前又被別的操作改掉。兩種都先問使用者。
- 其他錯誤：全部都沒有執行。有 `op` 時，它是有問題的那一項。

沒有生效的調整不會留著，軟體恢復後也不會補上；目前的值以 `get_state` 為準。

## 推桿與輸出

`get_state` 的 `main_output` 是主要輸出的代號，例如 Windows 的預設輸出；使用者只說「音量」而沒有說是哪一個時，通常是指它。沒有時不列出。

隱藏、收合與排法的 `shared`，主畫面與系統匣小面板各有一份。下面的 `fader.update`、`group.update` 與 `group.arrange` 都可以寫 `"screen": "flyout"` 改小面板的，沒有寫時是主畫面 (`"main"`)。

- 名稱、顏色、來源、鎖定、順序、音量與每個輸出的 `data` 兩邊共用，寫哪個 `screen` 都一樣。
- 使用者說「小面板」或「系統匣」時才改小面板的。小面板的在 `get_state` 的 `flyout_hidden`、`flyout_folded`、`master_flyout_hidden` 與 `flyout_layout_shared`。
- 圖示的滾輪與提示依小面板的隱藏決定主要輸出，所以主畫面隱藏它不影響滾輪；`main_output` 是主畫面的。
- 在小面板隱藏「喇叭」，主畫面不變：`{"id": "g3", "hidden": true, "screen": "flyout"}`。

- `fader.set`：`{"id", "db"}`
  - 設定音量。總輸出用輸出的 `master`。
  - 超過 `max_db` 時停在 `max_db`，回覆寫的是實際使用的值。
- `fader.mute`：`{"id", "mute": true}`
- `fader.add`：`{"group": 輸出, "source": 來源, "name"?, "color"?: "#rrggbb", "icon"?}`
  - 新增推桿。已經接通的路由都會自動列出，所以沒有推桿的就是還沒接通；會建立路由，並先保持靜音。
  - 復原後推桿改成隱藏，軟體裡的路由仍在。
- `fader.update`：`{"id", "name"?, "color"?, "icon"?, "title"?, "style"?, "maxDb"?, "hidden"?, "locked"?, "source"?, "screen"?}`
  - 名稱、顏色、圖示與隱藏都只改這一支。同一個來源的每一支要一起改時用 `source.update`。
  - `source` 換成控制別的來源，只限 `can_add_faders` 是 `true` 的輸出，總輸出不能用。原本的來源仍然接通，會另外列出一支推桿。
  - `removable` 的推桿寫上原本的 `source` 是重新接通，並先保持靜音。
  - `title` 是標題顯示什麼：`text` 名稱、`icon` 圖示、`both` 兩者。`icon` 是圖示的代號，只能用小寫英文、數字與 `-`，最多 40 個字。
  - `style` 單獨指定這一支的樣式，`null` 是取消指定，改用來源的樣式；來源也沒有指定時用全部推桿的樣式。可以用的樣式見 `settings.update`。
  - `maxDb` 是最大音量，也就是從 SoundFader 最高能調到幾 dB：-60 到 48，`null` 是恢復預設的 12。改變它不會改變目前的音量。
    - 實際的上限是 `max_db`，也就是它和軟體的上限中較低的；Matrix 最高 24，Windows 的程式與裝置最高 0。
    - 超過 12 可能非常大聲，提出前先告訴使用者。
    - 使用者在軟體裡調得更高時 `db` 會大於 `max_db`；下一次調整才會降下來。
- `fader.remove`：`{"id"}`
  - 只限 `removable` 的推桿，也就是軟體裡沒有這條路由的。其他的改用 `hidden`，刪了也會再列出來。
- `source.update`：`{"id": 來源, "name"?, "color"?, "icon"?, "title"?, "style"?}`
  - 改這個來源在每個輸出的推桿，推桿自己設定過的不變。來源在推桿的 `source`。`null` 恢復預設。
- `fader.order`：`{"group", "ids": [依順序的推桿]}`
- `group.update`：`{"id", "name"?, "hidden"?, "folded"?, "screen"?}`
  - `folded` 收合這個輸出，多個輸出並列的排法只顯示它的名稱與總輸出。沒有其他推桿的輸出一直是這樣，改它的 `folded` 會略過，不算錯誤。
- `group.order`：`{"ids": [依順序的輸出]}`
- `group.arrange`：`{"layout": 排法的識別碼, "order"?: [依順序的輸出], "data"?: {"<輸出>": 內容}, "shared"?: 內容, "folded"?: {"<輸出>": true}, "screen"?}`
  - 一次換好輸出的順序、收合、排法替多個輸出記住的內容，以及整個排法共用的內容。只換順序時用 `group.order`，只收合一個輸出時用 `group.update`。
  - 內容的格式由排法決定。內建的「分頁」「依序排列」沒有內容可以改，「清單」「正在播放」與「自由擺放」見下面。
  - `data` 與 `folded` 只寫有改變的輸出，`shared` 沒有改變就不寫，`null` 是清掉。現有的內容在 `get_state` 的 `layout_data` 與 `layout_shared`。
  - 每個輸出的 `data` 最多 2 KB，`shared` 最多 16 KB，都不能超過 16 層；`order` 沒列出的輸出留在原位。
  - 「清單」(`soundfader.layouts/list`) 只用 `shared`：`{"version": 1, "open": [輸出], "folded": [插件]}`。
    - `open` 是同時顯示的輸出，兩個以上才寫；只看一個時是空的。選項 `pinned` 是 `true` 時是釘選的輸出，一個也要寫，裝置不在時仍保留在裡面。
    - `folded` 是清單裡收合的段落，以插件的識別碼表示，例如 `matrix`。
  - 「正在播放」(`soundfader.layouts/flyout`) 只用 `shared`：`{"version": 1, "folded": [輸出]}`，是收合程式的輸出；和 `group.update` 的 `folded` 無關。小面板用的是這種排法時，要加 `"screen": "flyout"`。
  - 「自由擺放」(`soundfader.layouts/grid`) 的 `data`：`{"version": 1, "vertical"?: 排列, "horizontal"?: 排列}`，小面板也用主畫面的位置，直向與橫向各一份，沒寫的方向會清掉。
    - 排列是 `{"x", "y", "w"?, "h"?, "turn"?, "form"?: "strips|rows", "sizes"?}`。寬度分成 12 欄，一列 48px，`x`、`y` 從 0 開始。
    - `w`、`h` 是目前看到的格數，用來判斷收合後誰要靠回來，不會改變大小。要改大小時寫 `sizes`：`{"strips"|"rows"|"strips-folded"|"rows-folded": [寬, 高]}`，`null` 是依內容決定。
    - `form` 單獨決定這個輸出的方向：`strips` 直向、`rows` 橫向，沒寫就用這種排法的 `direction` 選項。
    - 位置重疊時 `turn` 大的留在原位，其他的移到空位。改動時一次寫出所有輸出的位置，並讓 `turn` 大於 `shared` 的 `turn`。
    - `shared` 是 `{"version": 1, "turn": 最後一次的次序, "reset": {"vertical": 次序, "horizontal": 次序}}`。改位置時，`data` 與 `shared` 寫同一個新的 `turn`，`reset` 照原本的值寫回。
    - 所有輸出的 `data` 與 `shared` 都寫 `null` 就重新依順序排好，直向與橫向都會清掉。只重排一個方向時，只寫 `shared`：`turn` 與那個方向的 `reset` 都寫比所有 `turn` 更大的次序，另一個方向的 `reset` 維持原本的值。

## 按鈕

這裡只能改按鈕的內容。按下按鈕與執行指令不能復原，要用 `press` 工具，見 [ai-guide.md](ai-guide.md)「按下按鈕」。

- `pad.add`：`{"text", "function", "x"?, "y"?, "w"?, "h"?, "style"?}`
  - 按鈕區是 8 欄 4 列，`x` 與 `y` 從 0 開始。沒寫位置時自動找空位，預設寬 2 高 1；`x` 與 `y` 要一起寫，少一個就兩個都重新找。
  - `function` 是按下時做什麼，見「功能」。
  - `text` 與選單項目的 `name` 最多 40 個字，不能換行。
  - `style` 是文字的樣子：`size` (11 到 28，預設 14)、`bold`、`italic`、`align` (`left`、`center`、`right`，預設 `center`)、`color` 與 `background` (`#rrggbb`，`null` 是預設)。`pad.update` 只寫要改的即可。
- `pad.update`：`{"id", …要改的欄位}`
  - `function` 要整個寫出來，不能只寫其中一部分。
- `pad.place`：`{"pads": [{"id", "x", "y", "w"?, "h"?}]}`
  - 一次移動多顆，可以互換位置。
- `pad.remove`：`{"id"}`

## 快捷鍵

- `shortcut.set`：`{"id": 按鈕或功能, "keys"?: "Ctrl+Alt+KeyM"|null, "global"?: true|false, "replace"?: true}`
  - `null` 是清除。同一組按鍵只能指定一次；已經有別的用途時，錯誤會指出是誰，寫 `replace` 就換過來，原本的變成沒有設定。
  - `keys` 是零個以上的 `Ctrl`、`Alt`、`Shift`、`Win`，加上一個按鍵在鍵盤上的位置：`KeyA`、`Digit1`、`F13`、`Numpad1`、`Comma`、`MediaPlayPause` 等，和瀏覽器的 `KeyboardEvent.code` 相同。
  - 方向鍵、Tab、Enter、空白鍵與 Esc 用來操作畫面，要加上 Ctrl、Alt 或 Win。
  - 按鈕的快捷鍵等於用滑鼠按下與放開它，目前的內容在 `get_state` 的 `pads`。
  - `global` 是在其他程式中也有效，按鈕與功能都可以，沒寫就不變。按鍵要包含 Ctrl、Alt 或 Win，或使用 F13 到 F24、媒體鍵。
    - `get_state` 列出 `blocked` 的現在不能從其他程式按，也不能打開：`confirm` 要在視窗確認、`menu` 要從選單選、`pointer` 要用滑鼠指著、`window` 只在視窗內有用、`typing` 是打字用的按鍵。
    - `problem` 是設定了但沒有生效：`taken` 已經由 Windows 或其他程式使用。
  - 功能的代號與目前的按鍵，在 `get_state` 帶 `settings: true` 時列在 `shortcuts`，`fixed` 的不能改：
    - `edit` 進入或離開編輯版面、`undo` 復原上一步、`settings` 開啟設定、`window` 顯示或隱藏 SoundFader、`reload` 重新載入介面。
    - `mute`、`solo` 對滑鼠指著的推桿靜音與獨奏。
    - `layout1` 到 `layout9` 切換到第幾個排法，順序和 `layouts` 相同。

## 選項與設定

- `function.run`：`{"function": 功能}`
  - 馬上執行，不必有按鈕。整批裡只能是 `until` 為 `stay` 的 `set`，例如更換輸出裝置：`{"function": {"type": "set", "items": [{"option": 選項, "item": 項目}]}}`。
  - `get_state` 的項目有 `state` 時不是可以直接使用：`needsAction` 要先處理，`unusable` 不能用。`status` 是短的說明，例如需要授權，`status_detail` 是完整的說明。仍可再試一次；沒有成功時維持原本的項目，請使用者先處理原因。
  - 項目有 `hidden` 時沒有列在使用者的選單，仍可選擇。
- `option.item.update`：`{"id": 選項, "item": 項目, "hidden"}`
  - 項目要不要列在選單。有些選項共用一份設定，例如每個裝置的虛擬音效格式，改一個就全部改變。
- `settings.update`：`{…要改的欄位}`
  - 用 `get_state` 的 `settings: true` 查看現有欄位。
  - `language` 是介面語言：`system` (預設)、`zh-TW`、`zh-CN`、`ja`、`en`。
  - `startWithWindows` 是開機時自動啟動，`alwaysOnTop` 是視窗保持在最上層，預設都是 `false`。
  - `closeToTray` 是關閉視窗時縮到系統匣，預設是 `true`；設為 `false` 時直接結束程式。
  - `soloButton` 是顯示獨奏按鈕，預設是 `true`。改成 `false` 會一併解除目前的獨奏。
  - `popup` 是哪些訊息主動跳出：`needed` 需要處理的 (預設)、`all` 全部、`none` 不跳出。
  - `aiMark` 是怎麼標示 AI 的改動：`flash` 閃動加標籤 (預設)、`tag` 只有標籤、`none` 不標示。
  - `accent` 是輔助色，寫成 `#rrggbb`，預設是 `#35e0c2`。
  - `step` 是滾輪與方向鍵每次調整幾 dB，`fineStep` 是按住 Shift 時；都是 0.1 到 6，預設 1 與 0.5。
  - `startHidden` 是開啟時隱藏到系統匣，預設是 `false`。下次開啟時生效，不影響目前的視窗。
    - 設為 `true` 後，開機自動啟動與使用者自己開啟都不顯示視窗。點系統匣圖示再按「開啟 SoundFader」，或再開啟一次才會顯示。
  - `layout` 是主畫面的排法，`layoutOptions` 是各種排法的選項：`{"<排法>": {"<選項>": 值}}`。方向、推桿高度、對齊與清單的位置都是排法的選項，每種排法各記一份。
    - 第一次換到一種排法時，代號相同、而且新的排法接受的選項沿用目前的值，其他用預設值；用過的恢復上次的選項。
    - 還原一種排法的預設值：`{"layoutOptions": {"soundfader.layouts/flow": null}}`。
    - 排法由插件提供，識別碼像 `soundfader.layouts/flow`。`get_state` 帶 `settings: true` 時，`layouts` 列出目前可以選的排法、選項與可以填的值。
      - `items` 的 `id` 是可以填的值；數字在 `min` 與 `max` 之間並從 `min` 起對齊 `step`，有 `auto` 時也可以填 `"auto"`。
      - 沒有這個選項，或值不符合時，整批都不套用。只填 `get_state` 列出的排法，沒列出的不會檢查。
      - 有 `when` 的選項，只在其他選項是那些值時有作用。
    - 內建的有五種：
      - `soundfader.layouts/list` 清單、`soundfader.layouts/tabs` 分頁。
      - `soundfader.layouts/flow` 依序排列、`soundfader.layouts/grid` 自由擺放。
      - `soundfader.layouts/flyout` 正在播放：只列出主要輸出與正在播放的程式，沒有選項。
      - `direction` 是推桿方向：`vertical` 或 `horizontal`。
      - `faderAlign` 是直向的推桿對齊：`left`、`center`、`right`。
      - `verticalWidth` 是直向推桿的寬度 (54 到 160 px)，`verticalHeight` 與 `horizontalHeight` 是推桿高度，`auto` 是配合視窗；自由擺放都沒有。
      - 清單另有 `side` (`left` 或 `right`)、`listWidth` (64 到 320 px) 與 `pinned` (`true` 是主畫面固定顯示 `open` 裡的輸出，點清單裡其他的在旁邊浮出)；依序排列另有 `columns`，是每列最多幾個 (`auto` 或 `"1"` 到 `"4"`)，視窗不夠寬時會減少。
    - 換成清單並改成橫向：`{"layout": "soundfader.layouts/list", "layoutOptions": {"soundfader.layouts/list": {"direction": "horizontal"}}}`。之前同時顯示好幾個輸出時會照舊；要只看一個，另外用 `group.arrange` 把 `shared` 的 `open` 寫成 `[]`，並保留原本的 `folded`；`pinned` 是 `true` 時先改成 `false`。看哪一個由使用者在清單點選。
    - 直向推桿固定 300 px 高：`{"layoutOptions": {"soundfader.layouts/flow": {"direction": "vertical", "verticalHeight": 300}}}`。
  - `style` 是全部推桿的樣式，`styleOptions` 是各種樣式的選項，格式、沿用與還原都和排法相同。推桿標題是樣式的選項 `title`。
    - 識別碼像 `soundfader.styles/inside`，`get_state` 帶 `settings: true` 時列在 `styles`。
  - 點系統匣圖示時打開的小面板，排法是 `flyout` 與 `flyoutOptions`，樣式是 `flyoutStyle` 與 `flyoutStyleOptions`。格式、能選的項目、沿用與還原都和主畫面相同，但各自記一份：改主畫面不會影響小面板，反過來也一樣。
    - 預設是 `soundfader.layouts/flyout` 與 `soundfader.styles/inside`。
    - 單支推桿指定的樣式只用在主畫面。輔助色、語言與 `soloButton` 兩邊共用。
    - 小面板換成旋鈕，主畫面不變：`{"flyoutStyle": "soundfader.styles/knob"}`。
  - `widgets` 是狀態列的小工具要不要顯示：`{"<小工具>": true}`。沒有寫的由插件決定，要確定顯示或不顯示就寫出來。
    - 識別碼像 `soundfader.matrix/summary`；結尾是 `summary` 的是插件回報的摘要，例如取樣率。
    - `widgetOptions` 是各個小工具的選項，格式和排法相同。
    - `get_state` 帶 `settings: true` 時，插件自己畫的小工具列在 `widgets`。
  - `sizes` 是使用者拖曳邊線調整的大小，單位 px，`null` 是恢復預設：`sidebar` 是編輯版面的側欄寬度 (250 到 600，預設 250)，`padRow` 是自訂按鈕區每一列的高度 (42 到 120，預設 42)。
    - 視窗放不下時只縮小顯示，設定不變。
  - `background` 是視窗背景：底色上面可以疊一張圖。`source` 是圖從哪裡來：`solid` 沒有、`mica` 桌布、`acrylic` 視窗後面、`image` 使用者選的圖片。
    - `mica`、`acrylic` 與 `image` 各記一份調整，欄位相同：`blur` 是模糊度 (0 到 100 px)、`dim` 是壓暗 (20 到 100%)、`saturation` 是飽和度 (0 到 200，100 是原本的顏色)。只寫要改的即可。
    - 壓克力由 Windows 負責模糊與上色，只有 `dim` 有作用。
    - `layers` 是背景透出來時各區塊的深淺：`content` 內容區、`card` 卡片、`button` 按鈕，都是 -60 到 12 的整數。
      - 負數疊深色、正數疊亮色、0 不疊加，數值是不透明度的百分比。預設是 -25、-25、-35。
      - 只寫要改的即可。`mica`、`acrylic` 與 `image` 共用，`solid` 時沒有作用。
    - `place` 是使用者的圖片放在哪裡：`fit` 是 `fill` 或 `contain`，`zoom` 是 100 到 300，`x` 與 `y` 是 0 到 100，50 是置中。
    - 圖片要請使用者在「設定 → 外觀」選擇；還沒選擇時，`image` 只有底色。
    - 改用桌布並調暗：`{"background": {"source": "mica", "mica": {"dim": 90}}}`。
  - `updateMode` 是更新方式：`ask` 僅通知、`onQuit` 結束時更新、`auto` 閒置時自動更新、`off` 不自動檢查。
    - 免安裝版不能自動更新，`onQuit` 與 `auto` 的作用和 `ask` 相同。
  - `betaUpdates` 是 `true` 時也接收測試版，取版本號最大的一版，不分測試版或正式版。測試版可能不穩定，提出前先告訴使用者。
    - 改成 `false` 時不會降回舊版，已經找到或下載的測試版會作廢，等到有更新的正式版。
    - 打開後約一分鐘內檢查；`updateMode` 是 `off` 時不會，要請使用者在「設定 → 關於」按「檢查更新」。
  - `logUsage` 是 `true` 時，每分鐘把主程式、畫面與插件的記憶體與 CPU 用量寫進紀錄檔，預設是 `false`。只在使用者要找出用量偏高的原因時打開，找完就關閉。
    - 紀錄檔與匯出診斷資料只有使用者能開啟，在「設定 → 關於」。
  - `get_state` 帶 `settings: true` 時，`update` 是上次檢查更新的結果，只能讀取。檢查、下載與安裝由使用者操作，或依 `updateMode` 進行。
    - `current` 是執行中的版本。`version` 是找到的新版，`beta` 代表它是不是測試版；沒有新版時都不列出。
    - `state` 是 `idle` (還沒有結果，或自動檢查失敗，這時會有 `problem`)、`checking`、`latest` (已經是最新)、`available`、`downloading`、`ready` (已下載，等著安裝)、`installing` 或 `failed` (使用者按的檢查失敗)。
    - `problem` 是檢查失敗的原因：`update.unreachable` 是連不上、次數限制或內容看不懂。
    - `can_install` 是 `false` 時是免安裝版，要請使用者自己下載。

## 功能

一顆按鈕接上一個功能。功能有五種，`sequence` 與 `choose` 裡可以放任何功能，包含彼此。

| `type` | 做什麼 | 欄位 |
|---|---|---|
| `set` | 讓選到的東西變成指定的樣子 | `items`、`until`、`capture` |
| `sequence` | 由上到下執行 | `steps`: [功能] |
| `choose` | 選一個 | `choices`: [{`name`, `function`}]，至少一個；`next`: `true` 是換到下一個，沒寫是開啟選單 |
| `wait` | 等時間到才繼續後面的步驟 | `seconds`: 1 到 86400 |
| `command` | 執行插件的指令 | `command`: 指令 |

- 每一種都可以加上 `"confirm": true`，要再按一次才執行。有 `user_only` 的指令與選項不必寫，一定要再按一次。
- `until` 是維持到什麼時候：
  - `stay` (沒寫就是這個)：維持這樣。
  - `press`：再按一次恢復原狀。
  - `release`：放開就恢復原狀。
- `items` 的每一項是下列其中一種：
  - 推桿：`{"faders": ["f1", "f2"]}` 或 `{"kind": 來源}`，加上 `"db": -20` 或 `"by": -12` (只能擇一，`by` 是 -60 到 60)、`"mute": true`，至少寫一個，沒寫的不變。
    - `faders` 可以包含總輸出。
    - `kind` 是這個來源或程式在所有輸出的推桿，之後才出現的也算，寫法和推桿的 `source` 相同。`"soundfader/master"` 是所有總輸出。
  - 選項：`{"option": 選項, "item": 項目}`
  - 開關：`{"switch": 開關, "on": true}`
- `"capture": true` 寫在 `pad.add` 或 `pad.update` 的 `set`：儲存按鈕時，`items` 換成當時讀得到的音量、靜音與選項，也就是「記下目前的狀態」。不包含開關與有 `user_only` 的選項；原本寫在 `items`、當時讀不到的會留著。`function.run` 不能用。
- 按鈕亮著或還沒做完時，再按一次就結束，並恢復 `press` 與 `release` 改過的內容。
- `wait` 之後沒有人在場，所以後面不能放 `release`、開啟選單的 `choose`、有 `confirm` 或 `user_only` 的內容。`get_state` 的 `problems` 會列出哪一步不能執行。
- 一顆按鈕最多 500 項、10 層。每個功能與 `items` 的每一項各算一項。

### 例子

```json
{"type": "set", "until": "press", "items": [{"kind": "<麥克風的來源>", "mute": true}]}
```

- 按住說話：`{"type": "set", "until": "release", "items": [{"faders": ["f1"], "mute": false}]}`
- 開會模式：`{"type": "set", "until": "press", "items": [{"faders": ["f2"], "mute": true}, {"faders": ["f3"], "db": -20}]}`
- 記下目前的狀態，之後一按就回來：`{"type": "set", "capture": true}`
- 切換輸出裝置：`{"type": "choose", "choices": [{"name": "喇叭", "function": {"type": "set", "items": [{"option": "<選項>", "item": "<喇叭>"}]}}, {"name": "耳機", "function": {"type": "set", "items": [{"option": "<選項>", "item": "<耳機>"}]}}]}`
- 先調小聲，30 分鐘後全部靜音：`{"type": "sequence", "steps": [{"type": "set", "items": [{"faders": ["f9"], "db": -20}]}, {"type": "wait", "seconds": 1800}, {"type": "set", "items": [{"kind": "soundfader/master", "mute": true}]}]}`
