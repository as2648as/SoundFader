# SoundFader

Windows 桌面程式，用推桿與按鈕控制其他軟體的音量，不必切換視窗。

![SoundFader 的主畫面：左側是輸出清單，中間是推桿，下方是按鈕](docs/images/main.png)

- 控制 VB-Audio Matrix 與 Windows 音效的音量、靜音與獨奏，並顯示即時音量。
- 自訂推桿、按鈕與場景，例如一鍵切換成開會用的音量。
- 四種語言：繁體中文、簡體中文、日文、英文。
- 可以加入其他插件，也可以讓 AI 工具協助設定；AI 的權限預設關閉。

SoundFader 是獨立的專案，和 VB-Audio 沒有關係，也不是由 VB-Audio 提供或認可。要控制 Matrix 時，請另外安裝 [VB-Audio Matrix](https://vb-audio.com/Matrix/)；沒有安裝也能控制 Windows 音效。

## 下載與安裝

需要 64 位元的 Windows 11。到[下載頁](https://github.com/as2648as/SoundFader/releases/latest)選一種：

- **安裝版** `SoundFader_<版本>_x64-setup.exe`：只裝給目前的使用者，不需要系統管理員權限，可以自動更新。
- **免安裝版** `SoundFader_<版本>_x64-portable.zip`：解壓縮後執行 `SoundFader.exe`。有新版時只會提示，要自己下載。

兩種使用同一份設定，存在 `%APPDATA%/SoundFader/`，同時只能開一個。

目前沒有程式碼簽章，Windows 可能顯示「Windows 已保護您的電腦」。可以先核對檔案的 SHA-256 和下載頁列出的相同，再按「其他資訊 → 仍要執行」：

```powershell
Get-FileHash .\SoundFader_<版本>_x64-setup.exe
```

## 更新

安裝版在「設定 → 關於」可以選：

| 更新方式 | 做什麼 |
|---|---|
| 提示我，按了才更新 (預設) | 有新版時顯示訊息，按「更新」才下載並重新啟動 |
| 自動下載，關閉時安裝 | 下次結束 SoundFader 時安裝，之後不會自己開啟 |
| 全部自動 | 超過 10 分鐘沒有操作時重新啟動；正在編輯版面、獨奏或按住按鈕時不會 |
| 不檢查更新 | 不會自動連線，仍可按「檢查更新」 |

更新前會先還原獨奏並存檔，設定與版面都會保留。下載的檔案要通過簽章檢查才會安裝。

## 會連到哪裡

- **GitHub**：開啟後與之後每天檢查一次更新，以及下載新版。選「不檢查更新」就不會自動連線。
- **這台電腦上的 VB-Audio Matrix**：UDP `127.0.0.1:6980`，不會離開這台電腦。

沒有使用統計，也不會送出你的設定。安裝時如果電腦沒有 WebView2，安裝檔會從 Microsoft 下載；Windows 11 已經內建。

## 移除

- **安裝版**：到 Windows 的「設定 → 應用程式」移除 SoundFader，開機啟動也會一併移除。
- **免安裝版**：先在 SoundFader 的「設定 → 一般」關閉「開機時自動啟動」，再刪除資料夾。

設定與版面預設保留。移除安裝版時勾選刪除應用程式資料，會一併刪除 `%APPDATA%/SoundFader/` (設定、版面、紀錄與外部插件) 和 `%LOCALAPPDATA%/com.zilin.soundfader/` (畫面的暫存)；免安裝版要自己刪除這兩個資料夾。

## 使用說明

關閉視窗會縮到系統匣，可在「設定 → 一般」改成結束程式。同一份設定只能開一個，重複開啟會叫出原本的視窗。

開啟、閒置與關閉都不會改變任何音量或靜音；例外是還原 SoundFader 自己用獨奏改過的靜音，以及靜音中的程式新增聲音。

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

### AI 工具

AI 工具啟動 `soundfader-mcp.exe`，它再透過本機的具名管道連到開著的 SoundFader。權限預設關閉，由使用者在 SoundFader 開放。

1. 在「設定 → AI 工具」選擇權限。
2. 按「複製連線設定」，貼到 AI 工具的 MCP 設定。

多數 AI 工具的設定寫法：

```json
{ "mcpServers": { "soundfader": { "command": "<資料夾>/soundfader-mcp.exe", "args": [] } } }
```

沒有自動套用：改版面與設定一律由使用者在視窗同意。

# 開發說明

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

正式版直接執行 `target/release/SoundFader.exe`，會連到真的 Matrix。設定、版面與紀錄檔在 `%APPDATA%/SoundFader/`。按 Ctrl+R 可以重新載入畫面，核心與插件不受影響。

| 參數 | 用途 |
|---|---|
| `--matrix-port <連接埠>` | 連到假的 Matrix，不連真的 |
| `--data <資料夾>` | 設定與 WebView2 的資料存到別的地方 |
| `--plugins <資料夾>` | 使用別的內建插件，預設是執行檔旁邊的 `plugins` |
| `--tray` | 開啟後留在系統匣，不顯示視窗；開機啟動時使用 |

加上 `--data` 時，「開機時自動啟動」只存成設定，不寫入登錄檔，也不會自動檢查更新。

用正式版測試時，前兩個參數都要加：

```sh
cargo run -p sf-matrix-sim    # 印出連接埠
target/release/SoundFader.exe --matrix-port <連接埠> --data target/test-data
```

開啟、閒置與關閉都不會寫入音量或靜音，`app/tests/safety.rs` 與 `app/tests/devices.rs` 用假的 Matrix 與假的 Windows 音效確認，後者包含裝置在使用中停止與恢復。

來源與輸出第一次出現時，會列出已經接通的路由；之後才在 Matrix 接通的不會自動加入。裝置停止時不算查過，恢復後會補列。查過的組合存在 `session.json` 的 `queried`。

## 介面

介面可以用假資料操作，不需要開啟 SoundFader：

```sh
pnpm dev:ui           # 開啟 http://localhost:1420/preview.html，修改後立即更新
pnpm build:preview    # 產生單一檔案 target/preview/soundfader-preview.html，可直接用瀏覽器開啟
```

介面測試使用電腦已有的 Edge 或 WebView2，不會下載瀏覽器。`tests/e2e/mockup/` 的基準圖由介面模擬頁產生。模擬頁是設計介面時用的單一 HTML 檔，不在這個 repo；改版後要重新產生：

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

要在 SoundFader 試用範例插件，到「設定 → 加入插件」選擇 `target/plugins/demo/`。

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

```sh
cargo build -p sf-mcp    # 產生 target/debug/soundfader-mcp.exe；pnpm build 會一起產生正式版
```

- 連到測試用的 SoundFader 時，`args` 加上相同的 `--data <資料夾>`。
- 權限由主程式強制，連線程式不能放寬。
- `docs/ai-*.md` 會放進程式提供給 AI。範例由 `app/tests/ai.rs` 實際套用，新增範例時要一起加入。
- 連線紀錄在設定資料夾的 `logs/connections.<日期>.log`。

## 檢查

```sh
pnpm check
```

依序檢查 Rust 格式、clippy、Rust 測試、Svelte 與 TypeScript 型別、Vitest、介面操作與截圖比對、套件授權，以及核心與介面沒有出現 Matrix 專用名稱。

- 直接使用的套件只能是 MIT 或 Apache-2.0。間接依賴的允許清單與個別例外寫在 `scripts/check-licenses.ts`。
- 檢查的 Matrix 名稱寫在 `scripts/check-core-names.ts`。
- 推送到 main 與 pull request 時，GitHub Actions 會執行同一個指令。Rust 版本取自 `Cargo.toml` 的 `rust-version`。
- GitHub 的 Windows 是伺服器版，字型不同，所以在那裡略過和模擬頁的截圖比對，其他測試照跑。截圖比對要在開發的電腦執行。

## 安裝檔

```sh
pnpm bundle    # 建置正式版，並在 target/bundle/ 產生安裝檔、免安裝版與 SHA256SUMS
```

- 第一次會下載 NSIS，放在 `target/.tauri/`。
- 安裝與移除時的額外步驟在 `app/installer/hooks.nsh`：結束安裝資料夾內的插件與 `soundfader-mcp.exe`、清掉舊版的檔案、保留或移除開機啟動。
- `THIRD-PARTY-NOTICES.txt` 由 `scripts/third-party.ts` 從已安裝的套件產生。
- 有設定環境變數 `TAURI_SIGNING_PRIVATE_KEY` 時，一併簽章並產生 `latest.json`。測試用的金鑰可以用 `pnpm tauri signer generate` 產生，不能用來發布。

## 發布

1. 修改 `Cargo.toml` 的 `[workspace.package] version`。版本只寫在這裡；執行 `cargo check` 更新 `Cargo.lock`。
2. 在 `CHANGELOG.md` 加上這個版本的一節。它會成為發布頁的說明，以及 SoundFader 裡「有新版」的內容。
3. 提交後推送標籤 `v<版本>`。GitHub Actions 會核對版本、執行完整檢查、建置並簽章，然後建立草稿。
4. 檢查草稿後按發布，使用者才收得到更新。要重做時先刪除草稿再重新執行。

簽章的私鑰放在 GitHub 名為 `release` 的 environment，secret 名稱是 `TAURI_SIGNING_PRIVATE_KEY`，沒有密碼；這個 environment 要限制只有 `v*` 標籤可以使用。公鑰在 `app/tauri.conf.json`。私鑰遺失後，已安裝的版本就收不到更新，只能請使用者重新安裝。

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
| `app/` | Tauri 主程式；`app/installer/` 是安裝檔的額外步驟 |
| `ui/` | Svelte 介面；`ui/state/fake/` 是預覽與測試用的假資料 |
| `tests/e2e/` | 介面操作測試，以及和模擬頁的截圖比對 |
| `scripts/` | 建置、檢查與發布的工具 |
| `.github/` | GitHub Actions 的檢查與發布 |
| `docs/` | 插件開發說明與協定參考，以及提供給 AI 的說明 |
