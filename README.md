# SoundFader

Windows 桌面程式，用推桿與按鈕控制其他軟體的音量。第一個支援的軟體是 VB-Audio Matrix。

目前可以控制 Matrix 與 Windows 音效的音量、靜音與獨奏，並顯示即時音量；也可以編輯推桿、按鈕與場景，並調整外觀與系統匣等設定。

## 需要的工具

- Windows 11，內建 WebView2
- [Rust](https://rustup.rs/) 1.101 以上，`cargo` 要在 PATH 內
- Visual Studio Build Tools 2022 的「使用 C++ 的桌面開發」
- Node.js 24.2 以上與 pnpm 12

## 開發

```sh
pnpm install
pnpm dev      # 開啟開發版視窗，修改介面會立即更新
pnpm build    # 產生 target/release/SoundFader.exe 與旁邊的 plugins/
```

`pnpm dev` 會連到假的 Matrix，設定存在 `target/dev-data/`，並可在終端機輸入假 Matrix 的指令，例如 `offline`。Windows 音效是真的，操作它的推桿會改變電腦的音量。

正式版正在執行時檔案不能覆寫，先設定 `CARGO_TARGET_DIR` 再執行 `pnpm build`，會放到那個資料夾的 `release/`。

## 執行

正式版直接執行 `target/release/SoundFader.exe`，會連到真的 Matrix。設定、版面與紀錄檔在 `%APPDATA%/SoundFader/`。同一份設定只能開一個，重複開啟會叫出原本的視窗。按 Ctrl+R 可以重新載入畫面，核心與插件不受影響。

| 參數 | 用途 |
|---|---|
| `--matrix-port <連接埠>` | 連到假的 Matrix，不連真的 |
| `--data <資料夾>` | 設定與 WebView2 的資料存到別的地方 |
| `--plugins <資料夾>` | 使用別的內建插件，預設是執行檔旁邊的 `plugins` |
| `--tray` | 開啟後留在系統匣，不顯示視窗；開機啟動時使用 |

關閉視窗會縮到系統匣，可在「設定 → 一般」改成結束程式。加上 `--data` 時，「開機時自動啟動」只存成設定，不寫入登錄檔。

用正式版測試時，前兩個參數都要加：

```sh
cargo run -p sf-matrix-sim    # 印出連接埠
target/release/SoundFader.exe --matrix-port <連接埠> --data target/test-data
```

開啟、閒置與關閉都不會寫入任何音量或靜音；例外是還原 SoundFader 自己用獨奏改過的靜音，以及靜音中的程式新增聲音。`app/tests/safety.rs` 與 `app/tests/devices.rs` 用假的 Matrix 與假的 Windows 音效確認這一點，後者包含裝置在使用中停止與恢復。

來源與輸出第一次出現時，會列出已經接通的路由；之後才在 Matrix 接通的不會自動加入。裝置停止時不算查過，恢復後會補列。查過的組合存在 `session.json` 的 `queried`。

### 程式的靜音與音量

- 在 SoundFader 靜音的程式，之後新增聲音時會自動跟著靜音，直到解除。在 Windows 音量混音程式解除也算，不會再靜音回去。
- 程式完全關閉後重新開啟，以 Windows 目前的音量與靜音為準，不套用 SoundFader 記住的值。

### 編輯版面

按工具列的「編輯版面」後，點推桿的名稱或按鈕，在側欄修改；拖曳圓點調整推桿的順序，拖曳清單或分頁調整輸出的順序。

- 新增推桿或變更來源後，會在該軟體接通路由。變更來源要按「套用」才生效。
- 刪除推桿不會中斷路由，之後可以從「新增推桿」加回來。
- 場景存下當時所有能操作的音量、靜音與選項，不包含開關，以及標示為有風險的選項。套用時略過已經不存在的項目。

### 外部插件

在「設定 → 加入插件」加入，選擇含有 `plugin.json` 的資料夾。加入後預設不啟用；插件的權限和一般程式相同，啟用前會先提醒。檔案複製在設定資料夾的 `plugins/`，內容改變後要重新同意。

用範例插件試試看：`pnpm build:plugin demo` 後選擇 `target/plugins/demo/`。

## 介面

介面可以用假資料操作，不需要開啟 SoundFader：

```sh
pnpm dev:ui           # 開啟 http://localhost:1420/preview.html，修改後立即更新
pnpm build:preview    # 產生單一檔案 target/preview/soundfader-preview.html，可直接用瀏覽器開啟
```

介面測試使用電腦已有的 Edge 或 WebView2，不會下載瀏覽器。`tests/e2e/mockup/` 的基準圖由介面模擬頁產生，模擬頁改版後要重新產生：

```sh
node tests/e2e/capture-mockup.ts <模擬頁的路徑>
```

## 插件

插件是獨立程式，用標準輸入輸出和 SoundFader 交換 JSON。寫法見 `docs/plugin-development.md`。

```sh
pnpm build:plugin demo    # 建置範例插件，放在 target/plugins/demo/
cargo run -p sf-plugin-check -- target/plugins/demo    # 檢查插件是否符合協定
pnpm schema               # 修改協定後，更新 docs/plugin-protocol.schema.json
```

### Matrix

插件沒有預設的連線對象，避免開發時動到使用中的 Matrix。平常連到假的 Matrix：

```sh
cargo run -p sf-matrix-sim                # 印出連接埠，並可輸入指令模擬 Matrix 離線、裝置停止、限制增益等狀況
pnpm build:plugin matrix --port <連接埠>
pnpm build:plugin matrix --real           # 連到真的 Matrix，會控制使用中的聲音
```

### Windows 音效

```sh
cargo run -p sf-plugin-windows --example read_only -- 10    # 唯讀列出裝置與程式，並顯示 10 秒內的變更
```

不要用檢查工具檢查 `target/plugins/windows`：它會把目前的音量、預設裝置等設定寫回電腦。自動測試已用假的 Windows 音效檢查過。

## AI 連接

AI 工具啟動 `soundfader-mcp.exe`，它再透過本機的具名管道連到開著的 SoundFader。權限預設關閉，由使用者在 SoundFader 開放。

```sh
cargo build -p sf-mcp    # 產生 target/debug/soundfader-mcp.exe；pnpm build 會一起產生正式版
```

多數 AI 工具的設定寫法：

```json
{ "mcpServers": { "soundfader": { "command": "<資料夾>/soundfader-mcp.exe", "args": [] } } }
```

- 連到測試用的 SoundFader 時，`args` 加上相同的 `--data <資料夾>`。
- 權限由主程式強制，連線程式不能放寬。沒有自動套用：改版面與設定一律由使用者在視窗同意。
- `docs/ai-*.md` 會放進程式提供給 AI。範例由 `app/tests/ai.rs` 實際套用，新增範例時要一起加入。
- 連線紀錄在設定資料夾的 `logs/connections.<日期>.log`。

## 檢查

```sh
pnpm check
```

依序檢查 Rust 格式、clippy、Rust 測試、Svelte 與 TypeScript 型別、Vitest、介面操作與截圖比對、套件授權，以及核心與介面沒有出現 Matrix 專用名稱。

- 直接使用的套件只能是 MIT 或 Apache-2.0。間接依賴的允許清單與個別例外寫在 `scripts/check-licenses.ts`。
- 檢查的 Matrix 名稱寫在 `scripts/check-core-names.ts`。

## 資料夾

| 路徑 | 內容 |
|---|---|
| `crates/sf-core/` | 規則與狀態，不碰檔案、網路與視窗 |
| `crates/sf-api/` | 控制接口，畫面、AI、遠端共用 |
| `crates/sf-protocol/` | 插件訊息格式，不依賴核心 |
| `crates/sf-host/` | 插件管理員 |
| `crates/sf-pipe/` | 本機具名管道：誰能連線，以及連線的格式 |
| `connectors/mcp/` | 把控制接口轉成 AI 工具使用的 MCP |
| `plugins/demo/` | 範例插件，也是測試用的假軟體 |
| `plugins/matrix/` | 內建的 Matrix 插件 |
| `plugins/windows/` | 內建的 Windows 音效插件 |
| `tools/matrix-sim/` | 假的 Matrix |
| `tools/plugin-check/` | 插件檢查工具 |
| `app/` | Tauri 主程式 |
| `ui/` | Svelte 介面；`ui/state/fake/` 是預覽與測試用的假資料 |
| `tests/e2e/` | 介面操作測試，以及和模擬頁的截圖比對 |
| `scripts/` | 檢查工具 |
| `docs/` | 插件開發說明與協定參考，以及提供給 AI 的說明 |
