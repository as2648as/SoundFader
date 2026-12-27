# SoundFader

Windows 桌面程式，用推桿與按鈕控制其他軟體的音量。第一個支援的軟體是 VB-Audio Matrix。

目前可以開啟空白視窗，還沒有推桿功能。插件協定、插件管理員、Matrix 插件與 Windows 音效插件已完成，但主程式還沒有接上插件。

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
cargo run -p sf-matrix-sim                # 印出連接埠，並可輸入指令模擬離線、限制增益等狀況
pnpm build:plugin matrix --port <連接埠>
pnpm build:plugin matrix --real           # 連到真的 Matrix，會控制使用中的聲音
```

### Windows 音效

```sh
cargo run -p sf-plugin-windows --example read_only -- 10    # 唯讀列出裝置與程式，並顯示 10 秒內的變更
```

不要用檢查工具檢查 `target/plugins/windows`：它會把目前的音量、預設裝置等設定寫回電腦。自動測試已用假的 Windows 音效檢查過。

## 檢查

```sh
pnpm check
```

依序檢查 Rust 格式、clippy、Rust 測試、Svelte 與 TypeScript 型別、Vitest、套件授權，以及核心沒有出現 Matrix 專用名稱。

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
| `plugins/matrix/` | 內建的 Matrix 插件 |
| `plugins/windows/` | 內建的 Windows 音效插件 |
| `tools/matrix-sim/` | 假的 Matrix |
| `tools/plugin-check/` | 插件檢查工具 |
| `app/` | Tauri 主程式 |
| `ui/` | Svelte 介面 |
| `scripts/` | 檢查工具 |
| `docs/` | 插件開發說明與協定參考 |
