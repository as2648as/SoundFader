# 插件協定參考

- 目的：查 SoundFader 與插件之間每一種訊息的格式、時機與時限。
- 內容索引：
  - 「傳輸」：每行一則的規則與上限。
  - 「一次完整的對話」：實際往來的內容。
  - 「SoundFader 送給插件」「插件送給 SoundFader」：所有方法。
  - 「值」「錯誤」：音量、開關、選項與錯誤代碼的寫法。
  - 「啟動、重啟與結束」「版本」：時限與相容規則。

這份是協定 0.2，只適用提供裝置能力 (`plugin.json` 有 `run`) 的插件；排法不使用這些訊息，見[寫一種排法](layout-plugins.md)。機器可讀的格式在 `docs/plugin-protocol.schema.json`，清單、文字與提醒的欄位見 [plugin-catalog.md](plugin-catalog.md)，設定頁的欄位見 [plugin-page.md](plugin-page.md)。

## 傳輸

- 使用標準輸入輸出與 JSON-RPC 2.0，每則訊息一行，UTF-8，結尾是換行。
- 單則上限 1 MB (1,048,576 bytes)，不支援批次。
- 標準輸出只能傳訊息。偵錯文字寫到標準錯誤，會存進這個插件的紀錄檔。
- 格式錯誤、不認得或超過上限的訊息會被略過，原因寫進紀錄檔。
- 紀錄檔依日期分檔，每天到 10 MB 就不再記錄，超過 7 天的會自動刪除。連續出現的相同內容只記第一次與總次數。
- 插件送得太快時，SoundFader 會暫停讀取，寫入標準輸出可能因此等待。
- 看不懂的欄位要忽略，不要當成錯誤。

## 一次完整的對話

`→` 是 SoundFader 送出，`←` 是插件送出：

```text
→ {"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocol":"0.2","host":{"name":"SoundFader","version":"0.1.0"}}}
← {"jsonrpc":"2.0","id":0,"result":{"protocol":"0.2"}}
→ {"jsonrpc":"2.0","id":1,"method":"configure","params":{"values":{}}}
← {"jsonrpc":"2.0","id":1,"result":{}}
← {"jsonrpc":"2.0","method":"status","params":{"connection":"connected"}}
→ {"jsonrpc":"2.0","id":2,"method":"list","params":{}}
← {"jsonrpc":"2.0","id":2,"result":{"groups":[{"id":"main","name":"My software"}],"sources":[{"id":"sound","name":"Volume"}],"faders":[{"id":"sound@main","group":"main","source":"sound","range":{"max":0.0},"volumes":["volume"]}]}}
→ {"jsonrpc":"2.0","id":3,"method":"watch","params":{"items":["volume"],"meters":[]}}
← {"jsonrpc":"2.0","method":"state","params":{"items":[{"id":"volume","value":-10.0}]}}
← {"jsonrpc":"2.0","id":3,"result":{}}
→ {"jsonrpc":"2.0","id":4,"method":"set","params":{"batch":1,"items":[{"id":"volume","value":-20.0}]}}
← {"jsonrpc":"2.0","id":4,"result":{}}
← {"jsonrpc":"2.0","method":"state","params":{"items":[{"id":"volume","value":-20.0,"batch":1}]}}
→ {"jsonrpc":"2.0","method":"shutdown","params":{}}
```

## SoundFader 送給插件

| 方法 | 用途 | 結果 |
|---|---|---|
| `initialize` | 第一個訊息，交換版本 | `{"protocol":"0.2"}` |
| `configure` | 套用設定頁的設定，見 [plugin-page.md](plugin-page.md)「套用設定」 | `{}` |
| `list` | 取得能控制的內容；有路由的插件還要回答 `known`，見 [plugin-catalog.md](plugin-catalog.md)「路由」 | 群組、推桿、來源、開關、選項與指令 |
| `watch` | 指定要回報的項目與電平，取代上一次的指定 | `{}` |
| `set` | 設定一批項目：`{"batch":1,"items":[…]}` | `{}` |
| `run` | 執行指令：`{"command":"…","event"?:"release"}`，見「指令的按法」 | `{}` |
| `icon` | 依代號取得圖示：`{"id":"…"}` | `{"type":"image/svg+xml","data":"<base64>"}` |
| `shutdown` | 準備結束；沒有 `id`，不用回覆 | 2 秒內自行結束 |

- 每個要求都要在 5 秒內回覆，否則插件會被重新啟動，見「啟動、重啟與結束」。
  - 耗時的工作在另外的執行緒做，先回覆；結果再用 `state` 或 `status` 通知，失敗時用 `notice` 說明原因。
- `configure` 在 `initialize` 之後一定先送一次，內容是使用者改過的設定，沒改過時是空的。
  - 設定會影響怎麼連線時，收到後才開始連線。
- `list` 只查詢，不能改變軟體。同時只會有一個，回覆後才送下一個。
- 用不到 `configure` 或 `icon`，或收到不認得的方法時，回覆錯誤 `-32601`。
- `set` 的回覆只代表收到。每個項目的結果用 `state` 回答一次，寫上同一個 `batch`；同一個項目又收到更新的設定時，只回答最新的。5 秒沒有回答視為沒有成功。
- `set` 的項目有 `"create": true` 時，才能建立還不存在的路由，而且要先靜音再建立。
  - 例外：沒有 `"create": true` 時不能建立，在回答的項目附 `reason`。
- 使用者一次指定好幾個屬於整個插件的選項或開關，而其中一個要改變時，會在同一個 `set` 全部送出，包含已經是那個值的。
  - 一個會連帶改變另一個時，同一個 `set` 指定的都照指定的，不看先後。

### 指令的按法

`event` 說明按鈕怎麼了，沒寫就是 `start`。只有清單裡寫了 `hold` 或 `stateful` 的指令會收到另外兩種：

| `event` | 什麼時候 |
|---|---|
| `start` | 按下，而且指令不亮、也沒有還沒做完的事 |
| `release` | 手放開了，或沒有人能繼續按著，例如視窗失去焦點。只有 `hold` 的指令會收到 |
| `end` | 按下，而且指令亮著或還沒做完；使用者修改或刪除按鈕時也會收到 |

- 亮著與還沒做完由插件用 `state` 的 `commands` 回報。要自己計算連按或循環時，一直回報不亮，就會每次都收到 `start`。
- 先送出 `state` 再回覆 `run`。按鈕「依序執行」好幾步時，回覆之後仍是 `busy` 就會等它做完，才執行下一步。
- 插件中斷時，指令視為已經結束，正在等它的按鈕不再繼續。

## 插件送給 SoundFader

| 方法 | 用途 | 什麼時候送 |
|---|---|---|
| `status` | 和軟體的連線狀態 | `initialize` 之後送一次，改變時再送 |
| `info` | 設定頁要顯示的資訊 | 內容改變時，每次都送全部 |
| `settings` | 設定頁可以調整的設定 | 啟動時；欄位改變時再送全部 |
| `state` | 實際的值，以及推桿與群組的狀態 | 見下方 |
| `meter` | 即時電平 | 有 `watch` 電平時，建議每秒 30 次 |
| `changed` | 清單變了 | 清單有任何改變時；SoundFader 會重新詢問 |
| `notice` | 提醒使用者 | 狀況出現時 |
| `withdraw` | 收回提醒：`{"id":"…"}` | 狀況解除時 |

- 插件不能送出要求，只能回覆與通知。
- `status` 的 `connection` 是 `connected`、`offline` 或 `restarting`。
  - 可附原因 `reason`。取樣率這類資訊用 `info` 送出。
- `meter` 來不及送時直接略過，之後也不補送：還沒處理的最多留一次。
  - 讀電平比間隔慢時，排隊會愈積愈多，擋住後面的 `set` 與 `watch`，最後超過 5 秒而被重新啟動。
- `state` 的 `items` 在三種時候送出：
  - 收到 `watch` 後，馬上回報每個項目目前的值。
  - `watch` 的項目改變時。
  - 每次 `set` 之後，不論值有沒有改變、有沒有在 `watch` 裡。
- 音量可以附上 `display`：軟體自己怎麼顯示這個音量，例如 `{"key":"volume.percent","args":{"percent":52}}`。
  - 滑鼠移到推桿的音量時顯示，主要數字仍是 dB。每次回報這個項目都要附上，沒附就不顯示。
  - 寫法和名稱相同，見 [plugin-catalog.md](plugin-catalog.md)「文字」。推桿有多個音量項目時，顯示第一個有附的。
- `state` 的 `groups`、`sources` 與 `faders` 回報使用中、閒置或不在，不受 `watch` 限制。
- `stateful` 的指令改變時，在 `state` 附上 `"commands":[{"id":"…","lit":true}]`，不受 `watch` 限制。每次寫出這個指令的全部狀態，沒寫的就是沒有：
  - `lit`：亮燈，代表再按一次會關掉。
  - `busy`：還沒做完。
  - `text`：按鈕上的第二行，寫法和名稱相同。
  - `leftMs`：還剩幾毫秒，由畫面倒數，不必一直更新。
  - `blocked`：目前不能按的原因。
- 插件為了避免突然出聲，自己先靜音時，在那個項目附上 `copiedFrom`，內容是照抄的靜音項目代號。SoundFader 會改成那支推桿自己的靜音，不含獨奏與按鈕的效果；沒附上時一律當成使用者設定的。
- `state` 的 `choices` 說明選項的項目能不能用：`{"in":"…","item":"…","state":"…"}`。只列有變動的，SoundFader 會記住，重新開啟後仍在。
  - `in` 是選項的代號，或 `displaySet` 的代號，後者套用到共用的全部選項。兩種代號不能重複；選項自己的狀態優先。
  - `state` 是下表其中一種。都仍可選擇，每次選擇都會送出 `set`。
  - 說明可以附 `label` (名稱旁的短字)、`note` (選擇後沒有成功時，顯示在項目下方) 與 `command` (說明下方的按鈕，填 `commands` 裡的指令代號)。
  - 暫時的失敗 (例如忙碌、逾時) 不要列入，只附 `reason`。
  - 原因解除後 (例如再次選擇成功) 要自己送出 `usable`。SoundFader 不會自己取消，因為只讀到這個值不代表原因已經解除。

| `state` | 意思 | 選單 |
|---|---|---|
| `usable` | 可以用；清掉 `in` 之前記住的狀態 | 照預設 |
| `needsAction` | 要先處理，例如取得授權 | 照預設，附上說明 |
| `unusable` | 不能用，例如裝置不支援 | 使用者沒有選過要不要顯示時，不列出 |

## 值

| 種類 | JSON | 例子 |
|---|---|---|
| 音量與電平 | 數字，單位 dB；負無限大寫成 `"-inf"` | `-6.5` |
| 靜音與開關 | `true`、`false` | `true` 是靜音 |
| 選項 | 項目的代號 | `"hall"` |

- 收到超過範圍的音量時，套用上下限再設定。
- `state` 要回報從軟體讀回來的值，不是剛才收到的值。
- 讀回的值和設定不同時，可在該項附 `reason`，說明為什麼沒有照設定改變。做不到的項目也一樣。
  - SoundFader 會用「無法調整」或「無法變更」的訊息顯示原因。
  - 值不同又沒附原因時，視為軟體自己的刻度，採用它停在的值，不顯示訊息。
  - 調整推桿失敗的原因和插件目前某一則 `notice` 的 `title` 相同時，只留下提醒，不重複說明。
- 電平在 0 dB 以上視為過載。

## 錯誤

| 代碼 | 意思 |
|---|---|
| `-32600` | 還沒 `initialize` 就收到其他要求 |
| `-32601` | 不認得的方法 |
| `-32602` | 參數不正確，或指令不存在 |
| `-32000` | 要求正確，但軟體做不到 |

`message` 是給開發者看的。要讓使用者看到原因時，加上 `data`：

```json
{"jsonrpc":"2.0","id":5,"error":{"code":-32000,"message":"device busy","data":{"reason":{"key":"error.busy"}}}}
```

## 啟動、重啟與結束

- 啟動後 5 秒內要完成 `initialize`。
- 出現下列情況時會自動重啟，依序等 1、2、5、10、30 秒；還在執行的會先強制結束。
  - 插件意外結束，或沒有在時限內完成 `initialize`。
  - 任何一個要求超過 5 秒沒有回覆。收到的要求收不回來，恢復後才執行會突然改變音量，所以不等它。
  - 拒絕 `list`，或清單的格式不正確。
  - 穩定執行 5 分鐘後，重新從 1 秒算起。
  - 停止：5 分鐘內失敗 5 次就不再重啟，由使用者重新啟動。
- 時限不計算電腦睡眠的時間；插件附加了 Windows 偵錯工具 (例如 Visual Studio、WinDbg) 時也不計算。
  - 其他語言自己的偵錯器 (例如 Node.js) 認不出來，停在中斷點超過 5 秒仍會被重新啟動。
- 重啟後 SoundFader 會重新 `configure`、`list` 與 `watch`，不會補送先前的音量與開關。
- 被控制的軟體沒有開啟時，插件要繼續執行並回報 `offline`，自己等它回來。
  - 停止：離線時收到的 `set` 要附 `reason` 回答，不能存起來等恢復後補送。
- 標準輸入關閉代表 SoundFader 已經結束，插件也要結束。
- SoundFader 結束時，Windows 會一併關閉插件和它開啟的程式。

## 版本

- 0.x 是試行期，次版號不同就不相容，SoundFader 會說明需要更新插件。
- 接入第二個真實軟體並確認夠用後，才定為 1.0；之後只增加、不破壞。
