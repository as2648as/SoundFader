# 開發 SoundFader 插件

- 目的：寫一個獨立程式，讓 SoundFader 認識並控制某個軟體。
- 前置條件：Rust 1.101 以上與 SoundFader 的原始碼；用其他語言寫時，照協定參考收發 JSON 即可。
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
   - 要讓使用者調整設定時，送出 `Form` 並實作 `configure`。SoundFader 會存檔，不必自己存。
   - 偵錯文字用 `eprintln!`，會寫進 SoundFader 的紀錄檔。
   - 停止：不要用 `println!`，標準輸出只能傳訊息。
3. 把執行檔和 `plugin.json` 放進同一個資料夾，見「插件資料夾」。
4. 在 SoundFader 的 repo 執行檢查工具，修正列出的問題：

   ```sh
   cargo run -p sf-plugin-check -- <插件資料夾>
   ```

   - 預設只把目前的值寫回去，不會改變軟體。
   - 加上 `--change-values` 會逐一降低音量 6 dB、開啟靜音，再恢復原值。
   - 例外：插件沒有連上軟體時，會略過回報與設定的檢查。
   - 停止：寫回目前的值也會影響使用中的軟體時，換成假的軟體再檢查，做法見 `plugins/windows/tests/`。
5. 自行測試指令、開關與選項。檢查工具不會動它們，因為可能中斷使用中的聲音。

## 最小範例

一個群組、一支推桿：

```rust,no_run
use sf_protocol::plugin::{Notifier, Plugin, serve};
use sf_protocol::{
    Catalog, Connection, Db, Fader, Group, SetFailure, SetItem, State, StateItem, Status, Value,
    Watch,
};

struct MyPlugin {
    notifier: Notifier,
    volume: Db,
}

impl MyPlugin {
    fn report_volume(&self) {
        self.notifier.send(&State {
            items: vec![StateItem {
                id: "volume".into(),
                value: Value::Level(self.volume),
                display: None,
                reason: None,
            }],
            ..State::default()
        });
    }
}

impl Plugin for MyPlugin {
    fn list(&mut self) -> Catalog {
        Catalog {
            groups: vec![Group {
                id: "main".into(),
                name: "My software".into(),
                ..Group::default()
            }],
            faders: vec![Fader {
                id: "master".into(),
                group: "main".into(),
                name: "Volume".into(),
                volumes: vec!["volume".into()],
                ..Fader::default()
            }],
            ..Catalog::default()
        }
    }

    fn watch(&mut self, watch: Watch) {
        if watch.items.iter().any(|id| id == "volume") {
            self.report_volume();
        }
    }

    fn set(&mut self, items: Vec<SetItem>) -> Vec<SetFailure> {
        let mut failed = Vec::new();
        for item in items {
            match (item.id.as_str(), item.value) {
                ("volume", Value::Level(volume)) => {
                    // 在這裡把音量送給真的軟體，再回報讀回來的值
                    self.volume = volume;
                    self.report_volume();
                }
                _ => failed.push(SetFailure {
                    id: item.id,
                    reason: None,
                }),
            }
        }
        failed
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

```text
my-plugin/
├─ plugin.json
├─ my-plugin.exe
└─ locales/          用到文字代號時才需要
   └─ en.json
```

```json
{
  "id": "com.example.my-plugin",
  "name": "My plugin",
  "version": "0.1.0",
  "protocol": "0.1",
  "run": ["my-plugin.exe"],
  "locale": "en"
}
```

- `id`：不會和別人重複，只能用小寫英文、數字、`-` 與 `.`，至少要有一個 `.`。
- `name`：顯示在狀態列的燈號、設定的左側與輸出清單的分段標題；清單很窄，名稱越短越好。
- `run`：第一個是執行檔，必須在插件資料夾內；其餘是啟動參數。
- `locale`：預設語言，沒寫時是 `en`。
- 啟動時的工作目錄是插件資料夾。
- 在「設定 → 加入插件」加入時，整個資料夾會複製到 SoundFader 的插件區，不能包含連結；更新時要先停用，再重新加入。
- 不要在插件資料夾裡寫入檔案。任何檔案改變後，SoundFader 會停用插件，要使用者重新同意。
  - 設定頁放不下的資料，存到 `%APPDATA%` 的其他資料夾。
- 需要直譯器的語言，可以在資料夾內放一個 `.cmd` 來啟動。
