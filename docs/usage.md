# Using SoundFader

[繁體中文](usage.zh-TW.md) ｜ [Back to the overview](../README.md)

SoundFader shows Matrix routes and Windows app volumes as faders in a single window. Without Matrix installed, it can still control Windows audio on its own.

- [Features](#features)
- [Installing](#installing)
- [Controls](#controls)
- [System tray](#system-tray)
- [Shortcuts](#shortcuts)
- [Plugins](#plugins)
- [AI tools](#ai-tools)
- [Updates](#updates)
- [Troubleshooting](#troubleshooting)
- [Uninstalling](#uninstalling)
- [Memory and CPU usage](#memory-and-cpu-usage)

## Features

- Faders grouped by output device, with mute, solo, master volume and live meters
- Volume and output device for individual Windows apps, plus switching the default device and spatial sound
- Custom buttons that change several things at once, and either keep the change, undo it on the next press, or undo it on release
- Buttons can also run steps in order, wait for a set time, offer a menu of choices, or capture the current volumes, mutes and plugin options to return to later
- A small panel in the system tray for the main output and the apps that are playing, without opening the window
- Keyboard shortcuts for buttons and common actions, which can also work while you use other apps
- Two-way sync with Matrix and Windows: faders update when a volume is changed elsewhere
- Five main window layouts: List, Tabs, In order, Free placement and Now playing
- Pinned outputs in the list, so the ones you use most always stay on screen
- Configurable fader styles, order, names, colors and icons, and window background; each fader can use a different style
- Support for other software through plugins
- AI tool access over MCP: AI can adjust volumes, press your buttons, and propose layout changes that are applied after user approval
- Interface languages: Traditional Chinese, Simplified Chinese, Japanese, English

SoundFader only sends control commands. Audio does not pass through it, so it adds no audio latency.

| All outputs at once | Button with a menu of choices |
|---|---|
| ![All outputs at once](images/overview.png) | ![Button with a menu of choices](images/pads.png) |
| **Editing the layout** | **Appearance** |
| ![Editing the layout](images/edit.png) | ![Appearance](images/appearance.png) |

## Installing

1. Get one of the following from the [download page](https://github.com/as2648as/SoundFader/releases). Versions marked "Pre-release" are beta versions and may be unstable; the stable version is marked "Latest":
   - `SoundFader_<version>_x64-setup.exe`: installer with automatic updates; no administrator rights required
   - `SoundFader_<version>_x64-portable.zip`: portable version; extract it and run `SoundFader.exe`. Updates are manual
2. Start SoundFader. Faders for Windows audio appear right away. If VB-Audio Matrix is running, SoundFader asks once whether to add it; after you click "Add Matrix", routes that are already connected appear and no volume changes. You can also enable it later on the Matrix page in Settings. Matrix routes appear only while Matrix is running.
3. Click the pencil icon in the bottom-right corner to edit the layout: add buttons, hide faders or change their order.

> [!WARNING]
> The app is not code-signed. Windows may show "Windows protected your PC" on first launch; select "More info", then "Run anyway" to continue. SHA-256 checksums are provided on the download page.

## Controls

| Action | Result |
|---|---|
| Scroll over a fader | Adjusts by 1 dB per step, or 0.5 dB while holding Shift. Both can be changed in Settings > General |
| Double-click a fader | Resets to 0 dB |
| Click the volume value | Enters an exact value |
| Right-click a fader | Opens a menu with mute, solo, the output device and other options |
| Drag a fader's name to another output | Moves it to that output, if the plugin supports it |
| Click an output title | Collapses or expands the output in the In order and Free placement layouts |
| Click + on an output in the list | Shows that output as well |
| Click "Pin outputs" in the status bar | Keeps the current output on screen; clicking another one in the list shows it beside the list |
| Scroll over a slider or number box | Changes the value; hold Shift for finer steps |
| Drag the edge of the list, the editing sidebar or the button area | Resizes it; double-click to reset |

After pinning outputs in the list, use + and − on an output to add or remove it. When you are done with an output shown beside the list, click it in the list again, press Esc or click the main area to close it.

Vertical faders in the List, Tabs and In order layouts have an adjustable width. Drag "Fader width" in the layout panel or in Settings > Layouts. By default the width follows the window: faders become slightly narrower when that saves a row. Knobs change size with the width.

Faders go up to +12 dB. To change this for a fader, select it while editing the layout and set "Maximum volume" in the sidebar, up to +24 dB for Matrix. Anything above +12 dB can be very loud.

A fader is marked as overloaded when its sound goes above full scale (0) on the meter; exactly 0 does not count. Turning the volume down usually prevents it. Windows never reports levels above 0, so Windows faders and devices are never marked.

In Settings > Appearance, you can choose the window background. When it shows through (Mica, acrylic or an image), the "Area shading" sliders make the content area, cards and buttons darker or lighter.

To make a similar button, select a button while editing the layout and click "Duplicate button". The copy has no shortcut.

## System tray

<img src="images/flyout.webp" width="440" alt="The tray panel: the main output and the apps playing on it at the top, another output below, and Open SoundFader at the bottom">

| Action | Result |
|---|---|
| Click the icon | Opens or closes the tray panel |
| Scroll over the icon | Adjusts the volume of the main output, up to 0 dB |
| Point at the icon | Shows the name and volume of the main output |
| Right-click the icon | Opens a menu where you can show or hide the window, press your buttons or quit |

The main output is the Windows default output. The panel shows it at the top, and lists other outputs only while an app is playing on them. Click the name of the main output to switch to another one, click the arrow to collapse the apps, or drag an app's name to another output.

To open the window, click "Open SoundFader" at the bottom of the panel. Click elsewhere or press Esc to close the panel. Choose its layout and fader style in Settings > Tray panel. Turn on "Preview the panel" there to keep it open and see each change as you make it.

Hiding, collapsing or pinning in the panel affects only the panel, not the main window, and vice versa. To show hidden items in the panel again, use "Hidden" at the bottom of Settings > Tray panel. Volume, mute, names and order are the same in both.

For new users, closing the window keeps SoundFader running in the tray; if you update from 0.3.1 or earlier, your setting stays the same. You can change this in Settings > General, and also choose to open SoundFader hidden in the tray.

The icon's menu cannot be used for buttons that must be held or confirmed. A red dot on the icon means that a button is currently muting something.

## Shortcuts

Assign keys in Settings > Shortcuts: editing the layout, opening settings, showing or hiding SoundFader, switching layouts, and muting or soloing the fader under the pointer. For your own buttons, select the button while editing the layout and assign the keys in the sidebar.

- Only Ctrl+Z (undo while editing the layout) and Ctrl+R (reload the interface) are assigned at first. Ctrl+R cannot be changed.
- Shortcuts work inside the SoundFader window. Turn on "Also works in other apps" to use one anywhere, even when the window is in the tray. The option appears when the keys include Ctrl, Alt or Win, or are F13 to F24 or a media key. It does not appear for buttons that must be confirmed in the window.
- Pressing and releasing a shortcut is the same as pressing and releasing the button, so it also works for push-to-talk.
- Keys are remembered by their position on the keyboard, so they stay in place when you change the keyboard layout.

## Plugins

Plugins can add support for other software and devices, new main window layouts, new fader styles, or status bar widgets. Select the plugin's folder in Settings > Add plugin, then enable it. Right-click the status bar to choose which widgets to show.

> [!WARNING]
> Device plugins are separate programs with the same permissions as any other program. Layout, style and widget plugins run inside the SoundFader window with the same permissions as SoundFader. SoundFader cannot restrict what they do. Only enable plugins from trusted sources.

## AI tools

In Settings > AI tools, choose an access level, then click "Copy" next to "Copy connection setup" and paste the result into the AI tool's MCP settings. "View only" lets AI read the current state, "Can control" also lets it change volumes, mutes and options such as the output device, and press your buttons, and "Ask before editing" also lets it propose layout and settings changes. Access is "Off" by default.

## Updates

Both versions check for updates once a day. By default the installed version only notifies you, and downloads and installs after you click "Update"; automatic updates can be enabled in Settings > About. The portable version only notifies you, and you download the new version yourself. Checks can be turned off on the same page.

Only stable versions are offered by default. To also get beta versions, turn on "Receive beta versions" in Settings > About. Turning it off keeps the current version until a newer stable version is available.

SoundFader connects to the internet only to check for and download updates from GitHub. Communication with Matrix stays on this computer. SoundFader does not collect usage data.

## Troubleshooting

Settings > About can open the log folder, or export the logs, system information and a summary of your settings as one file to attach when reporting a problem. The export does not include your user name, full file paths or text entered in plugin settings, and nothing is uploaded automatically.

## Uninstalling

- Installed version: remove it from Settings > Apps in Windows.
- Portable version: turn off "Start with Windows", then delete the folder.

Settings are kept in `%APPDATA%/SoundFader/` by default. Delete the folder manually, or select the option to delete app data when uninstalling the installed version.

## Memory and CPU usage

| Scenario | Memory | CPU |
|---|---|---|
| Just opened, 44 faders, meters moving | About 240 MB | About 2.2% |
| Just opened, 44 faders, no sound | About 185 MB | About 0.5% |
| After heavy use, 26 faders, meters moving | About 325 MB | About 2.2% |
| Minimized or in the system tray for 1 minute | About 40 to 95 MB | About 0.1% to 0.3% |

- Includes the main app, plugins and the WebView2 runtime that displays the window. The main app and plugins use about 23 MB; the rest is WebView2. This includes the tray panel, which is prepared in advance so that it opens at once.
- Memory is the private working set. CPU is the share of the whole computer.
- Each scenario was measured four times for 30 seconds, using 0.4.0 with all outputs shown, a 1180 × 800 window, and simulated Matrix and Windows audio.
- Test computer: Intel Core i5-12600K, 32 GB of memory, Windows 11. Actual usage varies with the number of faders and the computer.
