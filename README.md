# SoundFader

Windows 桌面程式，用推桿與按鈕控制其他軟體的音量。第一個支援的軟體是 VB-Audio Matrix。

目前只有專案骨架：可以開啟空白視窗，還沒有推桿功能。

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
| `app/` | Tauri 主程式 |
| `ui/` | Svelte 介面 |
| `scripts/` | 檢查工具 |
| `docs/` | 插件開發說明與協定參考 |
