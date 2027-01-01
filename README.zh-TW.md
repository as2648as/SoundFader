<p align="center"><img src="docs/images/icon.svg" width="88" alt=""></p>

<h1 align="center">SoundFader</h1>

<p align="center"><b>電腦上的每個聲音，都有自己的推桿</b><br>內建 Windows 音效 (包含虛擬音效) 與 VB-Audio Matrix 插件</p>

<p align="center"><a href="https://github.com/as2648as/SoundFader/releases"><b>下載</b></a> ｜ Windows 11 ｜ <a href="README.md">English</a></p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/zh-TW/hero-still.webp">
    <img src="docs/images/zh-TW/hero.webp" width="960" alt="SoundFader 的視窗：把一個程式從喇叭拖到耳機、切換排法與推桿樣式，再用一個按鈕同時改好幾支推桿">
  </picture>
</p>

## 亮點

<table>
<tr>
<td colspan="2" align="center">
<picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/images/zh-TW/flyout-clip-still.webp">
<img src="docs/images/zh-TW/flyout-clip.webp" width="480" alt="點系統匣的圖示打開小面板，調整一個程式的音量，點其他地方收起，再用滾輪在圖示上調音量">
</picture>
<h3>點圖示就能調</h3>
<p>不用打開視窗，點系統匣的圖示或在圖示上滾動，就能調音量。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/apps.webp" alt="把「音樂」從喇叭拖到耳機">
<h3>每個程式各自調</h3>
<p>每個程式有自己的音量，拖曳名稱就換到別的喇叭或耳機。</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/buttons.webp" alt="有選單的按鈕：日常、會議與夜間">
<h3>一鍵切換情境</h3>
<p>一個按鈕同時改好幾項，可以設快捷鍵，也能按住說話。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/ai.webp" alt="AI 提議新增按鈕，可以選擇拒絕或同意並套用">
<h3>請 AI 幫你調</h3>
<p>透過 MCP 接上 AI 工具；改版面或設定前會先問你。</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/looks.webp" alt="四支推桿並排，各用一種樣式">
<h3>排成你要的樣子</h3>
<p>五種排法、四種推桿樣式、透明背景，每支推桿都能用不同的樣式。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/plugins.webp" alt="使用範例插件的樣式，音量表是一格一格的燈">
<h3>可以擴充</h3>
<p>插件能加入新的裝置、排法、推桿樣式與狀態列小工具。</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/zh-TW/matrix.webp" alt="清單同時列出 Windows 與 Matrix 的輸出">
<h3>和 Matrix 同步</h3>
<p>在哪邊調，推桿都會跟著更新。聲音不經過 SoundFader，不增加延遲。</p>
</td>
</tr>
</table>

圖中的程式名稱與圖示是示範，實際使用時會顯示程式自己的圖示。

## 開始使用

1. 從[下載頁](https://github.com/as2648as/SoundFader/releases) 取得安裝版 (`setup.exe`) 或免安裝版 (`portable.zip`)。
2. 啟動 SoundFader，Windows 音效的推桿會直接出現。偵測到 VB-Audio Matrix 正在執行時，會問你要不要加入。
3. 拖曳推桿調整音量。要新增按鈕或調整版面時，按右下角的鉛筆圖示。
4. 平常點系統匣的圖示，就能在[小面板](docs/usage.zh-TW.md#系統匣)調音量，不用打開視窗。

> [!WARNING]
> 程式目前沒有程式碼簽章，首次執行時 Windows 可能顯示「Windows 已保護您的電腦」，選擇「其他資訊 → 仍要執行」即可繼續。下載頁提供 SHA-256 供核對檔案。

## 常見問題

**一定要裝 VB-Audio Matrix 嗎？**<br>
不用。沒有安裝時，可以單獨控制 Windows 音效。

**會增加聲音的延遲嗎？**<br>
不會。SoundFader 只傳送控制指令，聲音不會經過它。

**會上傳我的資料嗎？**<br>
不會。只有從 GitHub 檢查與下載更新時才連到網際網路，也不收集使用資料。

**吃多少資源？**<br>
44 支推桿、音量表持續跳動時，約 240 MB 記憶體與 2.2% CPU；縮到系統匣後約 40 到 95 MB。測量方式見[記憶體與 CPU 用量](docs/usage.zh-TW.md#記憶體與-cpu-用量)。

## 文件

- [使用說明](docs/usage.zh-TW.md)：完整功能、操作、快捷鍵、更新與疑難排解
- [連接 AI 工具](docs/usage.zh-TW.md#ai-工具)：權限與設定方式
- [寫插件](docs/plugin-development.md)：加入裝置、排法、推桿樣式與小工具

## 開發

> [!NOTE]
> 本專案以 vibe coding 方式開發，程式碼主要由 AI 撰寫，並經自動測試與實機操作驗證。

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
