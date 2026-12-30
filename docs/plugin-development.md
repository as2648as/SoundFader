# 開發 SoundFader 插件

- 目的：說明插件資料夾的格式，並寫一個獨立程式，讓 SoundFader 認識並控制某個軟體。
- 適用範圍：控制軟體的裝置插件，以及所有插件共用的「插件資料夾」。只提供排法時，看[寫一種排法](layout-plugins.md)；只提供推桿樣式時，看[寫一種推桿樣式](style-plugins.md)。
- 前置條件：Rust 1.101 以上、Node.js 24.2 以上與 SoundFader 的原始碼；用其他語言寫時，照協定參考收發 JSON 即可。
- 步驟一覽：建立專案 → 實作 `Plugin` → 組成插件資料夾 → 用檢查工具確認
- 完成後的結果：檢查工具顯示「結果：符合協定」。

訊息與生命週期見 [plugin-protocol.md](plugin-protocol.md)，清單、文字與提醒的欄位見 [plugin-catalog.md](plugin-catalog.md)，設定頁見 [plugin-page.md](plugin-page.md)。完整範例在 `plugins/demo/`。

## 步驟

1. 建立專案，加入 `sf-protocol`。它處理收發、版本交換與錯誤。

   ```toml
   [dependencies]
   sf-protocol = { path = "<SoundFader 原始碼>/crates/sf-protocol" }
   ```

2. 實作 `Plugin`，見「最小範例」。
   - 定時送出電平用 `Ticker`，主要工作另開執行緒時用 `spawn_worker`。暫停時不耗用 CPU，出錯時會重新啟動插件。
     - `Ticker` 每次交出一個 `Beat`，丟棄後才會有下一次。交給其他執行緒讀電平時，要連同 `Beat` 一起送過去，讀完才丟棄。
   - 要讓使用者調整設定時，送出 `Form` 並實作 `configure`。SoundFader 會存檔，不必自己存。
   - 偵錯文字用 `eprintln!`，會寫進 SoundFader 的紀錄檔。
   - 停止：不要用 `println!`，標準輸出只能傳訊息。
3. 把執行檔和 `plugin.json` 放進同一個資料夾，見「插件資料夾」。
4. 在 SoundFader 的 repo 執行檢查工具，修正列出的問題：

   ```sh
   pnpm check:plugin <插件資料夾>
   ```

   - 預設只把目前的值寫回去，不會改變軟體。
   - 加上 `--change-values` 會逐一降低音量 6 dB、開啟靜音，再恢復原值。
   - 例外：插件沒有連上軟體時，會略過回報與設定的檢查。
   - 停止：寫回目前的值也會影響使用中的軟體時，換成假的軟體再檢查，做法見 `plugins/windows/tests/`。
5. 自行測試指令、開關與選項。檢查工具不會動它們，因為可能中斷使用中的聲音。

## 最小範例

一個群組、一個來源，以及來源在群組裡的推桿：

```rust,no_run
use sf_protocol::plugin::{Notifier, Plugin, serve};
use sf_protocol::{
    Catalog, Connection, Db, Fader, Group, KnownRoute, Set, Source, State, StateItem, Status, Text,
    Value, Watch,
};

struct MyPlugin {
    notifier: Notifier,
    volume: Db,
}

impl MyPlugin {
    /// `batch` 是回答哪一次設定，不是設定造成的改變就不寫。
    fn report_volume(&self, batch: Option<u64>) {
        self.report(StateItem {
            id: "volume".into(),
            value: Some(Value::Level(self.volume)),
            batch,
            ..StateItem::default()
        });
    }

    fn report(&self, item: StateItem) {
        self.notifier.send(&State {
            items: vec![item],
            ..State::default()
        });
    }
}

impl Plugin for MyPlugin {
    fn list(&mut self, _: Vec<KnownRoute>) -> Catalog {
        Catalog {
            groups: vec![Group {
                id: "main".into(),
                name: "My software".into(),
                ..Group::default()
            }],
            faders: vec![Fader {
                id: "sound@main".into(),
                group: "main".into(),
                source: Some("sound".into()),
                volumes: vec!["volume".into()],
                ..Fader::default()
            }],
            sources: vec![Source {
                id: "sound".into(),
                name: "Volume".into(),
                ..Source::default()
            }],
            ..Catalog::default()
        }
    }

    fn watch(&mut self, watch: Watch) {
        if watch.items.iter().any(|id| id == "volume") {
            self.report_volume(None);
        }
    }

    fn set(&mut self, Set { batch, items }: Set) {
        for item in items {
            match (item.id.as_str(), item.value) {
                ("volume", Value::Level(volume)) => {
                    // 在這裡把音量送給真的軟體，再回報讀回來的值
                    self.volume = volume;
                    self.report_volume(Some(batch));
                }
                // 做不到的也要回答，原因的文字寫在 locales
                _ => self.report(StateItem {
                    id: item.id,
                    reason: Some(Text::new("error.unknown")),
                    batch: Some(batch),
                    ..StateItem::default()
                }),
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    serve(|notifier| {
        // 在這裡連線到軟體；連不上時回報 Offline，不要直接結束程式
        notifier.send(&Status {
            connection: Connection::Connected,
            ..Status::default()
        });
        MyPlugin {
            notifier,
            volume: Db(-10.0),
        }
    })
}
```

## 插件資料夾

一個插件可以提供好幾種能力，至少要有一種：

| 欄位 | 能力 | 內容 | 執行的地方 |
|---|---|---|---|
| `run` | 裝置：控制其他軟體 | 執行檔與啟動參數 | 獨立的程式 |
| `layouts` | 主畫面的排法，寫法見[寫一種排法](layout-plugins.md) | 一個 JavaScript 模組 | SoundFader 的畫面 |
| `styles` | 推桿的樣式，寫法見[寫一種推桿樣式](style-plugins.md) | 一個 JavaScript 模組 | SoundFader 的畫面 |
| `widgets` | 狀態列的小工具，寫法見[寫一個狀態列小工具](widget-plugins.md) | 一個 JavaScript 模組 | SoundFader 的畫面 |

全部都提供的插件：

```text
my-plugin/
├─ plugin.json
├─ my-plugin.exe
├─ layouts.js
├─ styles.js
├─ widgets.js
└─ locales/          用到文字代號時才需要
   └─ en.json
```

```json
{
  "id": "com.example.my-plugin",
  "name": "My plugin",
  "version": "0.1.0",
  "protocol": "0.2",
  "run": ["my-plugin.exe"],
  "layouts": "layouts.js",
  "styles": "styles.js",
  "widgets": "widgets.js",
  "locale": "en"
}
```

- `id`：不會和別人重複，只能用小寫英文、數字、`-` 與 `.`，至少要有一個 `.`。使用者的設定用它存檔，發布後不可更改。
- `name`：顯示在狀態列的燈號、設定的左側與輸出清單的分段標題；清單很窄，名稱越短越好。
  - 需要翻譯時寫成 `{ "key": "name" }`，並在每個語言檔寫 `name`。
- `run`：第一個是執行檔，其餘是啟動參數。啟動時的工作目錄是插件資料夾。
- `protocol`：使用的[插件協定](plugin-protocol.md)版本，有 `run` 時必填。
  - 沒有 `run` 時不必寫，也不檢查；其他能力只看自己宣告的 `api`。
- `layouts`、`styles`、`widgets`：需要的程式都各自打包在這一個檔案裡。
- `run` 與上面的檔案都必須在插件資料夾內。不需要的能力整個欄位都不寫。
- `locale`：預設語言，沒寫時是 `en`。
- 各種能力分開運作：裝置當掉時其他能力照常使用，反過來也一樣。
- 在「設定 → 加入插件」加入時，整個資料夾會複製到 SoundFader 的插件區，不能包含連結；更新時要先停用，再重新加入。
- 不要在插件資料夾裡寫入檔案。任何檔案改變後，SoundFader 會停用插件，要使用者重新同意。
  - 設定頁放不下的資料，存到 `%APPDATA%` 的其他資料夾。
- 需要直譯器的語言，可以在資料夾內放一個 `.cmd` 來啟動。
