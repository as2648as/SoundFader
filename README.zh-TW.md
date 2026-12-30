<p align="center"><img src="docs/images/icon.svg" width="88" alt="SoundFader"></p>

<h1 align="center">SoundFader</h1>

<p align="center">控制 VB-Audio Matrix 與 Windows 音效的推桿與按鈕面板，可用插件擴充</p>

<p align="center"><a href="https://github.com/as2648as/SoundFader/releases"><b>下載</b></a> ｜ Windows 11 ｜ <a href="README.md">English</a></p>

![主畫面](docs/images/zh-TW/main.png)

SoundFader 將 Matrix 的路由與 Windows 各程式的音量顯示為推桿，可在同一個視窗中調整。未安裝 Matrix 時，仍可單獨控制 Windows 音效。

> [!NOTE]
> 本專案以 vibe coding 方式開發，程式碼主要由 AI 撰寫，並經自動測試與實機操作驗證。

## 功能

- 依輸出裝置分組顯示推桿，提供靜音、獨奏、總輸出與即時音量表
- 調整 Windows 個別程式的音量與輸出裝置，切換預設裝置與虛擬音效
- 自訂按鈕，一次調整多項，可維持這樣、再按一次恢復，或放開就恢復
- 按鈕也能依序執行、等一段時間、從選單選一個，或記下目前的音量、靜音與插件的選項，之後一按就回來
- 與 Matrix 及 Windows 雙向同步，在其他地方變更音量時，推桿會一併更新
- 主畫面有四種排法：清單、分頁、依序排列與自由擺放
- 自訂推桿的樣式、順序、名稱、顏色與圖示，以及視窗背景；每支推桿可以用不同的樣式
- 透過插件支援其他軟體
- 透過 MCP 連接 AI 工具，由 AI 提出版面與按鈕的修改，經使用者同意後套用
- 介面語言：繁體中文、簡體中文、日文、英文

SoundFader 只傳送控制指令，聲音不會經過本程式，因此不會增加音訊延遲。

| 同時顯示所有輸出 | 從選單選擇的按鈕 |
|---|---|
| ![同時顯示所有輸出](docs/images/zh-TW/overview.png) | ![從選單選擇的按鈕](docs/images/zh-TW/pads.png) |
| **編輯版面** | **外觀** |
| ![編輯版面](docs/images/zh-TW/edit.png) | ![外觀](docs/images/zh-TW/appearance.png) |

## 使用方式

1. 從[下載頁](https://github.com/as2648as/SoundFader/releases) 取得其中一種版本。標示「Pre-release」的是測試版，可能不穩定；標示「Latest」的是正式版：
   - `SoundFader_<版本>_x64-setup.exe`：安裝版，支援自動更新，不需要系統管理員權限
   - `SoundFader_<版本>_x64-portable.zip`：免安裝版，解壓縮後執行 `SoundFader.exe`，需手動更新
2. 啟動 SoundFader，第一次使用時先選擇要控制的軟體。選擇 Matrix 時，接著確認要顯示的推桿，也可以稍後再處理；其他軟體會自動列出推桿。Matrix 執行中時，才會顯示它的路由。
3. 按右下角的鉛筆圖示可編輯版面，包含新增按鈕、隱藏推桿與調整順序。

> [!WARNING]
> 程式目前沒有程式碼簽章，首次執行時 Windows 可能顯示「Windows 已保護您的電腦」，選擇「其他資訊 → 仍要執行」即可繼續。下載頁提供 SHA-256 供核對檔案。

### 操作

| 操作 | 作用 |
|---|---|
| 在推桿上捲動滾輪 | 每格調整 1 dB，按住 Shift 時為 0.5 dB，可在「設定 → 一般」更改 |
| 雙擊推桿 | 重設為 0 dB |
| 點選音量數字 | 輸入數值 |
| 在推桿上按右鍵 | 開啟選單，包含靜音、獨奏與輸出裝置等選項 |
| 拖曳推桿的名稱到另一個輸出 | 換到那個輸出 (插件支援時) |
| 點選輸出標題 | 在「依序排列」與「自由擺放」中收合或展開輸出 |
| 在清單的輸出上按 ＋ | 同時顯示這個輸出 |

關閉視窗時會直接結束程式。可在「設定 → 一般」改為縮到系統匣，也可以選擇開啟時隱藏到系統匣。

### 插件

插件可以增加能控制的軟體或裝置，也可以增加主畫面的排法、推桿的樣式與狀態列的小工具。在「設定 → 加入插件」選擇插件的資料夾，加入後再啟用。在狀態列按右鍵可以選擇要顯示哪些小工具。

> [!WARNING]
> 裝置插件是獨立執行的程式，權限與一般程式相同；排法、樣式與小工具插件在 SoundFader 的畫面中執行，權限與 SoundFader 相同。SoundFader 無法限制其行為，請只啟用來源可信任的插件。

### AI 工具

在「設定 → AI 工具」選擇權限，再按「複製連線設定」旁的「複製」，貼到 AI 工具的 MCP 設定。「只能看」只能讀取目前的狀態；「可控制」還可以調整音量、靜音與輸出裝置等選項，並按下你做好的按鈕；要讓 AI 提出版面與設定的修改，選「編輯前詢問」。權限預設為「關閉」。

### 更新

兩種版本都每天檢查一次更新。安裝版預設只通知，按「更新」後才下載並安裝，也可在「設定 → 關於」改為自動更新。免安裝版只會通知，要自己下載新版。兩種版本都可在同一頁停用檢查。

預設只提供正式版。要一併取得測試版時，在「設定 → 關於」打開「接收測試版」。關閉後會保留目前的版本，有更新的正式版時才更新。

SoundFader 只為了從 GitHub 檢查與下載更新而連到網際網路，和 Matrix 的通訊只在這台電腦裡。SoundFader 不收集使用資料。

### 移除

- 安裝版：從 Windows 的「設定 → 應用程式」移除。
- 免安裝版：先關閉「開機時自動啟動」，再刪除資料夾。

設定檔預設保留在 `%APPDATA%/SoundFader/`，可手動刪除，或在移除安裝版時勾選刪除應用程式資料。

## 記憶體與 CPU 用量

| 情境 | 記憶體 | CPU |
|---|---|---|
| 剛開啟，44 支推桿，音量表持續跳動 | 約 185 MB | 約 1.7% |
| 剛開啟，44 支推桿，沒有聲音 | 約 190 MB | 約 0.3% |
| 頻繁操作後，26 支推桿，音量表持續跳動 | 約 285 MB | 約 1.6% |
| 最小化或縮到系統匣 1 分鐘後 | 約 40 到 75 MB | 低於 0.1% |

- 包含主程式、插件與顯示畫面用的 WebView2。其中主程式與插件約 22 MB，其餘是 WebView2。
- 記憶體是專用工作集，CPU 是占整台電腦的比例。
- 每個情境量三次，每次 30 秒。使用 0.1.0 之後的版本 (`a688846`)、總覽畫面、1180 × 800 的視窗與模擬的 Matrix。
- 測試電腦為 Intel Core i5-12600K、32 GB 記憶體、Windows 11。實際用量會隨推桿數量與電腦而不同。

## 開發

使用 Rust、Tauri 2 與 Svelte 5。

```sh
pnpm install
pnpm dev      # 啟動開發版，連接模擬的 Matrix；Windows 音效為實際裝置
pnpm check    # 執行所有檢查
```

- [開發說明](docs/development.md)：所需工具、建置、測試與發布
- [插件開發](docs/plugin-development.md)：裝置插件不限程式語言，範例位於 [plugins/demo](plugins/demo/)
- [主畫面排法開發](docs/layout-plugins.md)：使用 JavaScript 或 TypeScript
- [推桿樣式開發](docs/style-plugins.md)：使用 Svelte
- [狀態列小工具開發](docs/widget-plugins.md)：使用 JavaScript 或 TypeScript
- [AI 使用說明](docs/ai-guide.md)：AI 工具可執行的操作

### 架構

<p align="center"><img src="docs/images/zh-TW/architecture.svg" width="700" alt="架構圖：畫面與 AI 工具都經由控制接口到核心，核心再透過插件管理員與裝置插件控制 Windows 音效與 Matrix；排法與樣式插件在畫面中執行"></p>

- 畫面與 AI 工具都經由控制接口操作，權限檢查與復原集中處理。
- 核心不包含特定軟體的邏輯；支援新的軟體時加入裝置插件即可。
- 裝置插件是獨立的程式，當掉時不影響主程式；排法、樣式與小工具插件在畫面中執行。

## 授權

本專案採用 [MIT](LICENSE) 授權。

SoundFader 是獨立專案，與 VB-Audio 沒有關聯。
