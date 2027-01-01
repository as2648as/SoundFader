<p align="center"><img src="docs/images/icon.svg" width="88" alt=""></p>

<h1 align="center">SoundFader</h1>

<p align="center"><b>A fader for every sound on your PC</b><br>Built-in plugins for Windows audio, including spatial sound, and VB-Audio Matrix</p>

<p align="center"><a href="https://github.com/as2648as/SoundFader/releases"><b>Download</b></a> ｜ Windows 11 ｜ <a href="README.zh-TW.md">繁體中文</a></p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/hero-still.webp">
    <img src="docs/images/hero.webp" width="960" alt="The SoundFader window: an app is dragged from the speakers to the headphones, the layout and fader style change, and one button changes several faders">
  </picture>
</p>

## Highlights

<table>
<tr>
<td colspan="2" align="center">
<picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/images/flyout-clip-still.webp">
<img src="docs/images/flyout-clip.webp" width="480" alt="Clicking the tray icon opens a small panel, a fader changes one app, clicking elsewhere closes it, and scrolling over the icon changes the volume">
</picture>
<h3>Right from the tray</h3>
<p>Click the tray icon, or just scroll over it, to change the volume. No need to open the window.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/apps.webp" alt="Dragging the Music app from Speakers to Headphones">
<h3>A fader for every app</h3>
<p>Each app has its own volume. Drag its name to play it on other speakers or headphones.</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/buttons.webp" alt="A button with a menu: Everyday, Meeting and Night">
<h3>Change everything at once</h3>
<p>One button can change several things. Give it a shortcut, or hold it for push-to-talk.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/ai.webp" alt="AI proposes a new button, with the choices Decline and Allow and apply">
<h3>Let AI set it up</h3>
<p>Connect an AI tool over MCP. It asks you before it changes your layout or settings.</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/looks.webp" alt="Four faders side by side, each in a different style">
<h3>Make it yours</h3>
<p>Five layouts, four fader styles and see-through backgrounds. Every fader can have its own style.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/images/plugins.webp" alt="Faders in a style from the example plugin, with meters made of blocks">
<h3>Add what is missing</h3>
<p>Plugins can add devices, layouts, fader styles and status bar widgets.</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/matrix.webp" alt="Windows and Matrix outputs in the same list">
<h3>In sync with Matrix</h3>
<p>Change a volume anywhere and the faders follow. Audio never passes through SoundFader, so it adds no latency.</p>
</td>
</tr>
</table>

The app names and icons in these pictures are examples. SoundFader shows the real icons of your apps.

## Getting started

1. Download the installer (`setup.exe`) or the portable version (`portable.zip`) from the [download page](https://github.com/as2648as/SoundFader/releases).
2. Start SoundFader. Faders for Windows audio appear right away. If VB-Audio Matrix is running, SoundFader asks whether to add it.
3. Drag the faders. To add buttons or rearrange things, click the pencil icon in the bottom-right corner.
4. Click the tray icon any time to adjust volumes in a [small panel](docs/usage.md#system-tray), without opening the window.

> [!WARNING]
> The app is not code-signed. Windows may show "Windows protected your PC" on first launch; select "More info", then "Run anyway" to continue. SHA-256 checksums are provided on the download page.

## Questions

**Do I need VB-Audio Matrix?**<br>
No. Without it, SoundFader controls Windows audio on its own.

**Does it add audio latency?**<br>
No. SoundFader only sends control commands, and audio does not pass through it.

**Does it send my data anywhere?**<br>
No. It connects to the internet only to check for and download updates from GitHub, and it does not collect usage data.

**How much memory and CPU does it use?**<br>
About 240 MB and 2.2% CPU with 44 faders and moving meters, and about 40 to 95 MB in the system tray. See [how this was measured](docs/usage.md#memory-and-cpu-usage).

## Documentation

- [Using SoundFader](docs/usage.md): all features, controls, shortcuts, updates and troubleshooting
- [Connecting AI tools](docs/usage.md#ai-tools): access levels and setup
- [Writing plugins](docs/plugin-development.md): devices, layouts, fader styles and widgets (in Traditional Chinese)

## Development

> [!NOTE]
> This project is developed through vibe coding. Most of the code is written by AI and verified with automated tests and hands-on testing.

Built with Rust, Tauri 2 and Svelte 5.

```sh
pnpm install
pnpm dev      # start the dev build with a simulated Matrix; Windows audio is real
pnpm check    # run all checks
```

The guides below are in Traditional Chinese.

- [Development guide](docs/development.md): required tools, building, testing and releasing
- [Plugin development](docs/plugin-development.md): device plugins in any programming language; example in [plugins/demo](plugins/demo/)
- [Main window layout development](docs/layout-plugins.md): JavaScript or TypeScript
- [Fader style development](docs/style-plugins.md): Svelte
- [Status bar widget development](docs/widget-plugins.md): JavaScript or TypeScript
- [AI guide](docs/ai-guide.md): operations available to AI tools

### Architecture

<p align="center"><img src="docs/images/architecture.svg" width="700" alt="Architecture diagram: the window and AI tools both go through the control API to the core, which controls Windows audio and Matrix through the plugin host and device plugins; layout and style plugins run inside the window"></p>

- The window and AI tools both operate through the control API, which handles permission checks and undo in one place.
- The core contains no software-specific logic. Supporting new software only requires a device plugin.
- Device plugins are separate programs, so a crash does not affect the main app. Layout, style and widget plugins run inside the window.

## License

Licensed under [MIT](LICENSE).

SoundFader is an independent project and is not affiliated with VB-Audio.
