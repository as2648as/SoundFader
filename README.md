<p align="center"><img src="docs/images/icon.svg" width="88" alt="SoundFader"></p>

<h1 align="center">SoundFader</h1>

<p align="center">A fader and button panel for VB-Audio Matrix and Windows audio, extensible with plugins</p>

<p align="center"><a href="https://github.com/as2648as/SoundFader/releases"><b>Download</b></a> ｜ Windows 11 ｜ <a href="README.zh-TW.md">繁體中文</a></p>

![Main window](docs/images/main.png)

SoundFader shows Matrix routes and Windows app volumes as faders in a single window. Without Matrix installed, it can still control Windows audio on its own.

> [!NOTE]
> This project is developed through vibe coding. Most of the code is written by AI and verified with automated tests and hands-on testing.

## Features

- Faders grouped by output device, with mute, solo, master volume and live meters
- Volume and output device for individual Windows apps, plus switching the default device and spatial sound
- Custom buttons that change several things at once, and either keep the change, undo it on the next press, or undo it on release
- Buttons can also run steps in order, wait for a set time, offer a menu of choices, or capture the current volumes, mutes and plugin options to return to later
- Keyboard shortcuts for buttons and common actions, which can also work while you use other apps
- Two-way sync with Matrix and Windows: faders update when a volume is changed elsewhere
- Four main window layouts: List, Tabs, In order and Free placement
- Configurable fader styles, order, names, colors and icons, and window background; each fader can use a different style
- Support for other software through plugins
- AI tool access over MCP: AI can adjust volumes, press your buttons, and propose layout changes that are applied after user approval
- Interface languages: Traditional Chinese, Simplified Chinese, Japanese, English

SoundFader only sends control commands. Audio does not pass through it, so it adds no audio latency.

| All outputs at once | Button with a menu of choices |
|---|---|
| ![All outputs at once](docs/images/overview.png) | ![Button with a menu of choices](docs/images/pads.png) |
| **Editing the layout** | **Appearance** |
| ![Editing the layout](docs/images/edit.png) | ![Appearance](docs/images/appearance.png) |

## Usage

1. Get one of the following from the [download page](https://github.com/as2648as/SoundFader/releases). Versions marked "Pre-release" are beta versions and may be unstable; the stable version is marked "Latest":
   - `SoundFader_<version>_x64-setup.exe`: installer with automatic updates; no administrator rights required
   - `SoundFader_<version>_x64-portable.zip`: portable version; extract it and run `SoundFader.exe`. Updates are manual
2. Start SoundFader. On first launch, choose the software to control. For Matrix, you then confirm which faders to show, or leave that for later; other software lists its faders automatically. Matrix routes appear only while Matrix is running.
3. Click the pencil icon in the bottom-right corner to edit the layout: add buttons, hide faders or change their order.

> [!WARNING]
> The app is not code-signed. Windows may show "Windows protected your PC" on first launch; select "More info", then "Run anyway" to continue. SHA-256 checksums are provided on the download page.

### Controls

| Action | Result |
|---|---|
| Scroll over a fader | Adjusts by 1 dB per step, or 0.5 dB while holding Shift. Both can be changed in Settings > General |
| Double-click a fader | Resets to 0 dB |
| Click the volume value | Enters an exact value |
| Right-click a fader | Opens a menu with mute, solo, the output device and other options |
| Drag a fader's name to another output | Moves it to that output, if the plugin supports it |
| Click an output title | Collapses or expands the output in the In order and Free placement layouts |
| Click + on an output in the list | Shows that output as well |
| Click the tray icon | Shows or hides the window |
| Drag the edge of the list, the editing sidebar or the button area | Resizes it; double-click to reset |
| Right-click the tray icon | Opens a menu where you can press your buttons |

Closing the window quits the app. In Settings > General, you can keep it running in the system tray instead, and choose to open SoundFader hidden in the tray.

The tray menu cannot be used for buttons that must be held or confirmed. A red dot on the icon means that a button is currently muting something.

Faders go up to +12 dB. To change this for a fader, select it while editing the layout and set "Maximum volume" in the sidebar, up to +24 dB for Matrix. Anything above +12 dB can be very loud.

To make a similar button, select a button while editing the layout and click "Duplicate button". The copy has no shortcut.

### Shortcuts

Assign keys in Settings > Shortcuts: editing the layout, opening settings, showing or hiding SoundFader, switching layouts, and muting or soloing the fader under the pointer. For your own buttons, select the button while editing the layout and assign the keys in the sidebar.

- Only Ctrl+Z (undo while editing the layout) and Ctrl+R (reload the interface) are assigned at first. Ctrl+R cannot be changed.
- Shortcuts work inside the SoundFader window. Turn on "Also works in other apps" to use one anywhere, even when the window is in the tray. The option appears when the keys include Ctrl, Alt or Win, or are F13 to F24 or a media key. It does not appear for buttons that must be confirmed in the window.
- Pressing and releasing a shortcut is the same as pressing and releasing the button, so it also works for push-to-talk.
- Keys are remembered by their position on the keyboard, so they stay in place when you change the keyboard layout.

### Plugins

Plugins can add support for other software and devices, new main window layouts, new fader styles, or status bar widgets. Select the plugin's folder in Settings > Add plugin, then enable it. Right-click the status bar to choose which widgets to show.

> [!WARNING]
> Device plugins are separate programs with the same permissions as any other program. Layout, style and widget plugins run inside the SoundFader window with the same permissions as SoundFader. SoundFader cannot restrict what they do. Only enable plugins from trusted sources.

### AI tools

In Settings > AI tools, choose an access level, then click "Copy" next to "Copy connection setup" and paste the result into the AI tool's MCP settings. "View only" lets AI read the current state, "Can control" also lets it change volumes, mutes and options such as the output device, and press your buttons, and "Ask before editing" also lets it propose layout and settings changes. Access is "Off" by default.

### Updates

Both versions check for updates once a day. By default the installed version only notifies you, and downloads and installs after you click "Update"; automatic updates can be enabled in Settings > About. The portable version only notifies you, and you download the new version yourself. Checks can be turned off on the same page.

Only stable versions are offered by default. To also get beta versions, turn on "Receive beta versions" in Settings > About. Turning it off keeps the current version until a newer stable version is available.

SoundFader connects to the internet only to check for and download updates from GitHub. Communication with Matrix stays on this computer. SoundFader does not collect usage data.

### Troubleshooting

Settings > About can open the log folder, or export the logs, system information and a summary of your settings as one file to attach when reporting a problem. The export does not include your user name, full file paths or text entered in plugin settings, and nothing is uploaded automatically.

### Uninstalling

- Installed version: remove it from Settings > Apps in Windows.
- Portable version: turn off "Start with Windows", then delete the folder.

Settings are kept in `%APPDATA%/SoundFader/` by default. Delete the folder manually, or select the option to delete app data when uninstalling the installed version.

## Memory and CPU usage

| Scenario | Memory | CPU |
|---|---|---|
| Just opened, 44 faders, meters moving | About 185 MB | About 1.7% |
| Just opened, 44 faders, no sound | About 190 MB | About 0.3% |
| After heavy use, 26 faders, meters moving | About 285 MB | About 1.6% |
| Minimized or in the system tray for 1 minute | About 40 to 75 MB | Below 0.1% |

- Includes the main app, plugins and the WebView2 runtime that displays the window. The main app and plugins use about 22 MB; the rest is WebView2.
- Memory is the private working set. CPU is the share of the whole computer.
- Each scenario was measured three times for 30 seconds, using a build after 0.1.0 (`a688846`), the overview, a 1180 × 800 window and a simulated Matrix.
- Test computer: Intel Core i5-12600K, 32 GB of memory, Windows 11. Actual usage varies with the number of faders and the computer.

## Development

Built with Rust, Tauri 2 and Svelte 5.

```sh
pnpm install
pnpm dev      # start the dev build with a simulated Matrix; Windows audio is real
pnpm check    # run all checks
```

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
