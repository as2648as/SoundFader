# SoundFader

Windows 桌面程式，用推桿與按鈕控制其他軟體的音量。第一個支援的軟體是 VB-Audio Matrix。

目前開啟的視窗只有標題列，還沒有推桿功能。介面元件、插件協定、插件管理員與範例插件已完成，但主程式還沒有把它們接起來。

## 需要的工具

- Windows 11，內建 WebView2
- [Rust](https://rustup.rs/) 1.101 以上，`cargo` 要在 PATH 內
- Visual Studio Build Tools 2022 的「使用 C++ 的桌面開發」
- Node.js 24.2 以上與 pnpm 12

## 開發

```sh
pnpm install
pnpm dev      # 開啟開發版視窗，修改介面會立即更新
pnpm build    # 產生 target/release/soundfader.exe
```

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
| `plugins/demo/` | 範例插件，也是測試用的假軟體 |
| `tools/plugin-check/` | 插件檢查工具 |
| `app/` | Tauri 主程式 |
| `ui/` | Svelte 介面；`ui/state/fake/` 是預覽與測試用的假資料 |
| `tests/e2e/` | 介面操作測試，以及和模擬頁的截圖比對 |
| `scripts/` | 檢查工具 |
| `docs/` | 插件開發說明與協定參考 |
