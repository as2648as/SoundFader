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

程式有兩個視窗，各自載入畫面並連到核心，所以內容一定相同：

| 視窗 | 畫面 | 排法與樣式 |
|---|---|---|
| 主視窗 | `ui/main.ts`、`ui/App.svelte` | 設定的 `layout`、`layoutOptions`、`style`、`styleOptions` |
| 系統匣的小面板 | `ui/flyout.ts`、`ui/Flyout.svelte` | 設定的 `flyout`、`flyoutOptions`、`flyoutStyle`、`flyoutStyleOptions` |

- 共用的部分在 `ui/components/Screen.svelte` (選單、提示與拖曳) 與 `MainView.svelte` (排法)。小面板不能編輯版面，要編輯或跳到別頁時叫出主視窗。
- 兩個畫面選的排法與樣式互不影響，規則相同，由 `ui/state/look.svelte.ts` 的 `Look` 決定讀寫哪一份。主視窗的 `panel.looks` 兩份都有，設定頁才能改小面板的。
- 要看到什麼、怎麼擺，每個畫面各自一份；聲音、外觀、鎖定與順序共用：
  - 各自一份的是隱藏、收合、按鈕區的收合，以及排法自己存的 `shared` (例如清單的釘選)。操作用 `screen` 指定畫面，沒有寫的是主畫面。
  - 存檔與控制接口都把主畫面的放在外層，小面板的放在同一層的 `flyout`，核心用 `crates/sf-core/src/layout.rs` 的 `Screens` 讀寫。沒有 `flyout` 的存檔，開啟時沿用主畫面的一次，所以不必加一版，0.3.1 也讀得懂。
  - 畫面在 `ui/state/screens.ts` 換成自己那一份，其他程式不必分辨。
  - 只算位置的排法要在主畫面編輯，位置與它的 `shared` 是一組，所以小面板沿用主畫面的，只有收合是自己的。
  - 編輯版面看不到小面板，所以小面板的修改不算一步，Ctrl+Z 不會退回它。
  - 圖示的滾輪與提示用小面板的主要輸出，主畫面隱藏預設輸出時才不會改調別的。
- 焦點移走就收起小面板，唯一的例外是主視窗用 `keep_flyout` 說現在要留著 (正在顯示它的設定頁)。規則只在 `app/src/desktop.rs` 的 `focus_left`。
- 小面板在主畫面畫好後才建立，之後一直藏著，打開時才不用等。視窗的大小固定，內容較矮時用視窗的形狀去掉多餘的部分，見 `app/src/flyout.rs`。
- 畫面停住或當掉時，兩個視窗一起重新載入，只算一次失敗。
- 快捷鍵由主視窗處理；正在使用小面板時，只有「在其他程式中也有效」的才有作用。

快捷鍵的功能清單在 `crates/sf-core/src/shortcut.rs`，設定頁、按鍵處理與 AI 工具都讀它。增加功能時：

- 加一列，並用 `Elsewhere` 決定在其他程式中按下時怎麼執行：`Run` 直接執行，視窗縮在系統匣時也一樣；`Open` 先叫出視窗；`Host` 由主程式執行，不經過畫面；`Never` 不能設成在其他程式中也有效，並附原因。
- 在 `ui/shortcuts/features.ts` 寫執行方式，並在語言檔加上名稱。

按鈕能不能從其他程式按，和系統匣與 AI 用同一個檢查 (`crates/sf-core/src/press.rs`)；不能按的時候不登記，按鍵照常交給正在使用的程式。

用 `--data` 開啟的副本不會向 Windows 登記快捷鍵，才不會搶走正在使用的 SoundFader 的按鍵。

`settings.json` 與 `layout.json` 每次開啟時備份到 `backups/`，內容和最近一份相同就不重複：

- 損壞或不見時，用最近的一份恢復，並馬上寫回。
- 格式改變時加一版，開啟時只轉換一次並馬上存成新的格式，其他程式只認得目前的格式：
  - `settings.json` 在 `crates/sf-api/src/settings/old.rs` 轉換。
  - `layout.json` 與 `session.json` 在 `app/src/upgrade.rs` 一起轉換，因為還原紀錄用到版面的代號。轉換不寫入音量，各版本的存檔在 `app/tests/fixtures/saves/`。
  - 版面最後才寫。中途結束時版面還是舊的，下次會重新轉換，結果相同。
- 轉換前的最後一份備份會一直保留，換回舊版的程式時由它恢復；還沒備份好就不會取代原檔。
- 要重設時，連 `backups/` 裡的一起刪除，否則會由備份恢復。主檔損壞而且沒有備份時改用預設值，但不會再出現使用教學。
- 讀不到時先重試幾秒，仍讀不到就不開啟，也不更動檔案。

設定頁選的放在 `settings`；程式自己記得的事放在 `remembered`：看過的說明 (`seen`)、收合的區域 (`folded`) 與有沒有背景圖片 (`image`)。後者不能用 `settings.update` 修改，所以 AI 也不能提案。新增說明時只要換一個代號，用 `page.seen` 記下。

存檔都交給同一個背景流程 (`app/src/saver.rs`)，只寫最新的內容；版面的格式轉換例外，開啟時直接寫入。必須先存好才能做的事，要等它回報：獨奏、按鈕與 AI 改動的還原紀錄存好後，調整才會送給插件；其他操作不等。結束程式時最多等 5 秒讓檔案寫完。

| 參數 | 用途 |
|---|---|
| `--matrix-port <連接埠>` | 連到假的 Matrix，不連真的 |
| `--data <資料夾>` | 設定與 WebView2 的資料存到別的地方 |
| `--plugins <資料夾>` | 使用別的內建插件，預設是執行檔旁邊的 `plugins` |
| `--tray` | 這一次開啟後留在系統匣，不顯示視窗 |
| `--show` | 這一次開啟後顯示視窗 |

後兩個都沒有時，由「開啟時隱藏到系統匣」決定，設定檔讀不到或損壞時顯示視窗。更新或恢復畫面而重新開啟自己時，會加上其中一個來維持原本的狀態。

加上 `--data` 時，「開機時自動啟動」只存成設定，不寫入登錄檔，也不會自動檢查更新。

用正式版測試時，前兩個參數都要加：

```sh
cargo run -p sf-matrix-sim    # 印出連接埠
target/release/SoundFader.exe --matrix-port <連接埠> --data target/test-data
```

開啟、閒置與關閉都不會自己改變音量或靜音，只有還原例外：關閉時解除獨奏與按住的按鈕；獨奏中被強制結束後再開啟時，只還原自己改過的靜音。`app/tests/safety.rs` 與 `app/tests/devices.rs` 用假的 Matrix 與假的 Windows 音效確認，後者包含裝置在使用中停止與恢復。

在 Matrix 接通的路由都會自動列出，不想看的用隱藏。由舊版更新時，更新前就接通、但版面沒有的推桿先隱藏：還沒找完的輸出記在 `layout.json` 的 `unconverted`，找完就拿掉；當時不在的裝置等它回來再處理。

第一次開啟直接進主畫面，接著出現使用教學：

- `plugin.json` 沒有寫 `detect` 的內建插件自動啟用，也就是 Windows、排法與樣式；推桿照平常的規則自動出現。
- 寫了 `detect` 的 (Matrix) 不啟用。看到它控制的軟體正在執行時貼出一則訊息，由使用者決定要不要加入：
  - 看完教學時檢查一次，之後每次主視窗從看不到變成看得到時檢查，沒有計時器。
  - 只讀取執行中的程式名稱 (`app/src/running.rs`)，不啟動插件，也不連到任何軟體。
  - 每個插件只提示一次。貼出時就記進 `settings.json` 的 `known`，不論使用者按了哪個按鈕或沒有理它；之後仍可在設定的插件頁啟用。
- `known` 是處理過的內建插件：自動啟用、提示過或使用者自己啟用的。更新後新增的內建插件不在裡面，所以套用相同的規則。

要重看時，正式版換一個 `--data` 資料夾；預覽頁按「第一次開啟」。

使用教學 (`ui/tour/`) 在插件列出推桿後出現，看過就不再自動出現，「設定 → 關於」可以重看。它依畫面上的元件量位置，每次更新畫面都重新量測；要圈的元件用 `data-tour` 標示，推桿用 `data-channel`，不可依賴樣式的 class。教學使用目前的排法，沒有切換輸出的地方 (`data-tour="outputs"`) 時略過那一步。

## 介面

介面可以用假資料操作，不需要開啟 SoundFader：

```sh
pnpm dev:ui           # 開啟 http://localhost:1420/preview.html，修改後立即更新
pnpm build:preview    # 產生單一檔案 target/preview/soundfader-preview.html，可直接用瀏覽器開啟
```

介面測試使用電腦已有的 Edge 或 WebView2，不會下載瀏覽器。

模擬頁是設計介面時用的單一 HTML 檔，不在這個 repo，分成兩種：

- 小任務模擬頁：每個小任務一份，只放這次新增或修改的功能，以及看懂它所需的最少周邊畫面。討論中的修改只改這一份。
- 完整模擬頁：整個專案只有一份，用來展示全部功能。擁有者確認小任務的設計後，才把定案的做法加進來；沒選上的做法不加。

`tests/e2e/mockup/` 的基準圖由完整模擬頁產生，改版後要重新產生：

```sh
node tests/e2e/capture-mockup.ts <模擬頁的路徑> [只產生名稱開頭相同的]
```

README 與使用說明的圖片由預覽的假資料產生，介面改變後重拍：

```sh
node tests/e2e/capture-readme.ts [只產生名稱開頭相同的]    # 更新 docs/images/，中英文各一套
```

- 首頁的動畫、小面板的動畫、亮點圖與分享預覽圖的內容在 `tests/e2e/readme/scenes.ts`，圖裡的文字在 `words.ts`。動畫約 10 秒，每一格都要截圖，所以重拍要幾分鐘；超過 5 MB 會停止。
- 程式用一般的名稱與自製的圖示，不放真實軟體的商標，也不放自己電腦的裝置名稱。
- 只能呈現已經有的功能。
- 分享預覽圖放在 `target/readme/social-preview.png`，改變後由擁有者到 GitHub 的「Settings → General → Social preview」上傳。

## 插件

插件是一個資料夾，可以提供裝置、主畫面的排法、推桿的樣式與狀態列的小工具，一種以上，格式見[插件開發](plugin-development.md)：

- 裝置是獨立的程式，用標準輸入輸出和 SoundFader 交換 JSON。
- 排法是在畫面裡執行的 JavaScript 模組，寫法見[寫一種排法](layout-plugins.md)，自由擺放的見[寫一種自由移動與縮放的排法](layout-plugins-free.md)。排法也可以自己畫整個主畫面，內建的「清單」(`plugins/layouts/list/`)、「分頁」(`plugins/layouts/tabs/`) 與「正在播放」(`plugins/layouts/flyout/`) 就是這樣寫的；接口在 `ui/layout-plugins/view.ts`，還沒有完整的說明。內建的在 `plugins/layouts/`，和外部插件用相同方式載入；主程式自己只有一種備用排法。
- 樣式是打包後的 Svelte 元件，寫法見[寫一種推桿樣式](style-plugins.md)。內建的在 `plugins/styles/`，載入方式和排法相同，主程式自己也只有一種備用樣式。
- 小工具是在畫面裡執行的 JavaScript 模組，寫法見[寫一個狀態列小工具](widget-plugins.md)，接口在 `ui/widget-plugins/api.ts`。
  - 插件回報的 `summary` 也是一個小工具。

```sh
pnpm build:plugin demo    # 建置範例插件，放在 target/plugins/demo/
pnpm check:plugin target/plugins/demo    # 檢查插件是否符合協定，以及排法與樣式是否正確
pnpm build:styles <插件資料夾>    # 打包別的地方的樣式插件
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

## 紀錄檔

放在設定資料夾的 `logs/`，每份檔案每天到 10 MB 就不再記錄，超過 7 天的會自動刪除：

| 檔案 | 內容 |
|---|---|
| `soundfader.<日期>.log` | 開啟時的環境、每個插件的連線變化、程式當掉與畫面沒有處理的例外 |
| `<插件識別碼>.<日期>.log` | 插件的錯誤輸出與重新啟動 |
| `connections.<日期>.log` | AI 工具等外部連線 |
| `updates.<日期>.log` | 檢查與下載更新的失敗 |
| `usage.<日期>.log` | 每分鐘的記憶體與 CPU，只有打開「設定 → 關於 → 記錄記憶體與 CPU 用量」時才寫。CPU 以整台電腦為 100% |

所有紀錄都經過 `crates/sf-host/src/log.rs`，由背景的執行緒寫入，所以：

- 同一個來源連續出現相同的內容時只寫第一次，換了內容、換日或正常結束時補上總共幾次。會輪流出現的內容要分成不同的來源，才能各自合併。
- 需要注意的問題用 `Log::error`，在檔案裡可以用「錯誤」找到。主程式拿不到 `Log` 的地方用 `app/src/report.rs`，不要只用 `eprintln!`，正式版沒有主控台。
- 寫入前拿掉個人內容 (`private.rs`)：絕對路徑只留下最後一段，使用者名稱與插件設定的文字換成 `***`。

「匯出診斷資料」把執行環境 (`environment.txt`)、設定摘要 (`settings.json`) 與所有紀錄檔放進一個壓縮檔，見 `app/src/diagnostics.rs`。

## AI 連接

```sh
cargo build -p sf-mcp    # 產生 target/debug/soundfader-mcp.exe；pnpm build 會一起產生正式版
```

- 連到測試用的 SoundFader 時，`args` 加上相同的 `--data <資料夾>`。
- 每次最多等使用者同意 50 秒。要改時在 `args` 加上 `--approval-wait <秒>`，並比 AI 工具自己的時限短。
- 權限由主程式強制，連線程式不能放寬。
- `docs/ai-*.md` 會放進程式提供給 AI。範例由 `app/tests/ai.rs` 實際套用，新增範例時要一起加入。
- 連線紀錄在設定資料夾的 `logs/connections.<日期>.log`，見[紀錄檔](#紀錄檔)。

## 檢查

```sh
pnpm check
```

依序檢查 Rust 格式、clippy、Rust 測試、Svelte 與 TypeScript 型別、Vitest、介面操作與截圖比對、套件授權、核心與介面沒有出現 Matrix 專用名稱，以及文件的連結與圖片都存在。

- 開發途中只跑受影響的測試，`pnpm check` 在交件前跑一次。
- 失敗時先修到失敗的項目通過，再完整跑一次。
- 在背景執行的檢查與重拍基準圖都要設時限，超過就停止並查原因。
- 直接使用的套件只能是 MIT 或 Apache-2.0。間接依賴的允許清單與個別例外寫在 `scripts/check-licenses.ts`。
- 檢查的 Matrix 名稱寫在 `scripts/check-core-names.ts`。
- 文件只檢查 repo 內的檔案與章節，不連到外部網址，可以單獨執行 `pnpm check:docs`。
- 推送到 main、`release/` 開頭的分支與 pull request 時，GitHub Actions 執行和 `pnpm check` 相同的內容，分成幾個同時執行的工作 (`.github/workflows/ci.yml`)。Rust 版本取自 `Cargo.toml` 的 `rust-version`。
  - 在 `pnpm check` 增加項目時，也要加進 `ci.yml` 對應的工作。
  - 介面測試用 `--shard` 平均分成幾份，要改份數只改 `matrix.shard`。單獨執行其中一份用 `pnpm check:e2e --shard=1/3`。
  - 「檢查結果」是總結，全部通過才算通過。
  - 同一個 commit 推送到兩個分支時只檢查一次：後面的等前面的結束，通過就直接用它的結果，沒有通過就自己再檢查。要真的重跑時，在 GitHub 按「Re-run all jobs」。
  - Rust 的快取只由 main 寫入，只放別人的套件。
- GitHub 的 Windows 是伺服器版，字型不同，所以在那裡 (環境變數 `GITHUB_ACTIONS` 是 `true`) 略過和模擬頁的截圖比對，其他測試照跑。截圖比對要在開發的電腦執行；介面測試開始時會印出有沒有略過。

正式版的畫面有內容安全政策，插件的檔案也由主程式提供，這些在預覽裡測不到。修改插件的載入方式後，先執行 `pnpm build` 再實際開啟正式版檢查：

```sh
pnpm check:app
```

測試使用假的 Matrix、獨立的設定資料夾與留在系統匣的視窗，不載入 Windows 音效插件，所以不會影響使用中的聲音。它不在 `pnpm check` 裡，因為要先建置正式版。

留在系統匣的視窗平常每秒只更新一次畫面，每次點擊都要等一兩秒，所以測試開啟程式時會解除更新率的限制，見 `tests/app/app.ts` 的 `BROWSER_ARGS`。

## 安裝檔

```sh
pnpm bundle    # 建置正式版，並在 target/bundle/ 產生安裝檔、免安裝版與 SHA256SUMS
```

- 第一次會下載 NSIS，放在 `target/.tauri/`。
- 安裝與移除時的額外步驟在 `app/installer/hooks.nsh`：結束安裝資料夾內的插件與 `soundfader-mcp.exe`、在新檔都寫好後刪除新版沒有的舊檔、保留或移除開機啟動。
- 修改 `hooks.nsh` 後執行 `pnpm check:installer`：在 `target/tmp/` 用假的檔案實際更新、中斷與移除一次。它不在 `pnpm check` 裡，因為需要第一次 `pnpm bundle` 下載的 NSIS。
- `THIRD-PARTY-NOTICES.txt` 由 `scripts/third-party.ts` 從已安裝的套件產生。WebView2 載入程式的授權另外放在 `scripts/licenses/`，載入程式的版本改變時會停止並要求更新。
- 有設定環境變數 `TAURI_SIGNING_PRIVATE_KEY` 時，一併簽章並產生 `latest.json`；簽章只寫在 `latest.json` 裡，不另外留下 `.sig`。測試用的金鑰可以用 `pnpm tauri signer generate` 產生，不能用來發布。

## 發布

分支：

- `main` 放下一版的開發。功能分支先 rebase 到 `main`，再快轉合併 (`git merge --ff-only`)，不留合併 commit。
- 功能做齊後，從 `main` 開 `release/<版本號>`，例如 `release/0.3.0`，之後只收修正。`v0.3.0` 與它的修正版 `v0.3.1` 都掛在 `release/0.3.0`；下一個功能版本再開 `release/0.4.0`。
- 修正先提交到 release 分支，再 cherry-pick 回 `main`。
- 版本開始寫程式後，新想法排到下一版。

步驟都在 release 分支進行：

1. 修改 `Cargo.toml` 的 `[workspace.package] version`。版本只寫在這裡；執行 `cargo check` 更新 `Cargo.lock`。
2. 在 `CHANGELOG.md` 加上這個版本的一節，用「### 更新後會改變」「### 新功能」「### 修正」分類。它會接在發布頁的下載表格後面，也會以純文字顯示在 SoundFader 裡「有新版」的內容。
   - 最前面用一到三句話講這一版最值得看的改變。
3. 核對文件，這一版沒有改到的寫明不用改：
   - 首頁的亮點、操作步驟或圖片有改變時，更新 `README.md`、`README.zh-TW.md` 與 `docs/usage*.md`，兩種語言一起改，並重拍圖片。
   - 新增或改變的插件接口與 AI 操作，對應的文件在同一個版本更新。
   - 執行 `pnpm check:docs`，確認連結與圖片都存在。
4. 提交並推送 release 分支，再建立有說明的標籤並推送：

   ```sh
   git tag -a v<版本> -m "SoundFader <版本>"
   git push origin v<版本>
   ```

   GitHub Actions 會核對版本、建置並簽章，然後建立標成 Pre-release 的草稿，附上安裝檔、免安裝版、`latest.json` 與 `SHA256SUMS`。建置前先查同一個 commit 推送到分支時的檢查紀錄：

   - 已經通過時直接建置，所以先等 release 分支的檢查通過，再推送標籤。
   - 還在執行、沒有通過或查不到時，執行一次完整檢查，通過才建置。
5. 檢查草稿，再依有沒有把握選一種發布。草稿一律先標成 Pre-release，避免沒有確認就送給所有人；要重做時先刪除草稿再重新執行。
   - 用 `gh release download v<版本> --dir <資料夾>` 下載草稿的全部檔案來核對，並留到下一步比對。
   - 大型版本為最重要的新功能做一段短動圖，首頁的亮點與發布說明共用；小修正版不做。
     - 放在發布說明最前面的文字下方，不寫進 `CHANGELOG.md`，因為 SoundFader 裡會變成一串網址。
     - 圖要在推送標籤前做好並提交，發布說明才能用標籤的網址，例如 `https://raw.githubusercontent.com/as2648as/SoundFader/v<版本>/docs/images/flyout-clip.webp`。
   - 已經用建置好的程式試用過、確認沒問題：直接發布成正式版，所有使用者都收得到。

     ```sh
     gh release edit v<版本> --draft=false --prerelease=false --latest
     ```

   - 想先讓別人試，或還沒有把握：保留「Set as a pre-release」後按發布，這一版就是測試版，只有打開「接收測試版」的使用者收得到。
6. 發布後，不登入，從公開網址重新下載全部檔案。不能只看發布的指令有沒有成功：它可能回覆錯誤 500，公開後也可能有幾分鐘下載不到檔案。

   ```sh
   curl -fL --create-dirs --output-dir <另一個資料夾> -O https://github.com/as2648as/SoundFader/releases/download/v<版本>/<檔名>    # 每個檔案一次
   curl -sI https://github.com/as2648as/SoundFader/releases/latest    # location 是目前的正式版
   ```

   - 指令回覆錯誤時，先用 `gh release view v<版本>` 看目前的狀態，還是草稿才再送一次。
   - 安裝檔、免安裝版、`latest.json` 與 `SHA256SUMS` 都能下載，內容和第 5 步核對過的草稿相同。下載不到時過幾分鐘再試。
   - 發布成正式版時，`releases/latest` 是這一版；發布成測試版時，仍是原本的正式版。
7. 發布後發現問題時，不論是正式版或測試版，都不更換已經發布的檔案；修正後用下一個版本號從第 1 步重來。
8. 先發布成測試版的，確認安裝、更新與這一版的改動都沒問題後，把同一個版本改成正式版。安裝檔與簽章不必重做，已經裝了這個測試版的使用者也不必更新：

   ```sh
   gh release edit v<版本> --prerelease=false --latest
   ```

   改完後照第 6 步再確認一次。

程式怎麼找更新：

- 查 GitHub 最近的 100 個發布，取比目前新而且版本號最大的一版。沒有時顯示已經是最新版本，還沒有任何發布時也一樣。
- 沒有打開「接收測試版」時略過標成 Pre-release 的，其他都相同。草稿、沒有附 `latest.json`，或標籤不是 `v<版本>` 的不算。
- 0.1.0 只看 `releases/latest`，所以改成正式版時仍要加上 `--latest`。
- 不會更新到比目前舊的版本，所以測試版有問題時要出新的版本號，不能只刪除發布。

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
| `plugins/demo/` | 範例插件，同時提供裝置、排法與樣式，也是測試用的假軟體 |
| `plugins/layouts/` | 內建的排法：清單、分頁、依序排列、自由擺放與正在播放 |
| `plugins/styles/` | 內建的推桿樣式 |
| `plugins/matrix/` | 內建的 Matrix 插件 |
| `plugins/windows/` | 內建的 Windows 音效插件 |
| `tools/matrix-sim/` | 假的 Matrix |
| `tools/plugin-check/` | 插件檢查工具 |
| `app/` | Tauri 主程式；`app/installer/` 是安裝檔的額外步驟 |
| `ui/` | Svelte 介面；`ui/tour/` 是使用教學，`ui/state/fake/` 是預覽與測試用的假資料，`ui/layout-plugins/`、`ui/style-plugins/` 與 `ui/widget-plugins/` 是排法、樣式與小工具的接口與合格測試 |
| `tests/e2e/` | 介面操作測試，以及和模擬頁的截圖比對；`tests/e2e/readme/` 是 README 圖片的內容 |
| `tests/app/` | 開啟正式版的測試 |
| `scripts/` | 建置、檢查與發布的工具 |
| `.github/` | GitHub Actions 的檢查與發布 |
| `docs/` | 使用說明、插件、排法、樣式與小工具的開發說明、協定參考，以及提供給 AI 的說明 |
