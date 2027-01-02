<p align="center">
  <b>English</b> ·
  <a href="docs/readme/README.es.md">Español</a> ·
  <a href="docs/readme/README.fr.md">Français</a> ·
  <a href="docs/readme/README.de.md">Deutsch</a> ·
  <a href="docs/readme/README.it.md">Italiano</a> ·
  <a href="docs/readme/README.pt-BR.md">Português (Brasil)</a> ·
  <a href="docs/readme/README.ja.md">日本語</a> ·
  <a href="docs/readme/README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: The PowerToys utilities, rewritten in Rust to use a fraction of the memory." src="docs/readme/cover.webp" width="100%">

<p align="center">
  <b>The PowerToys utilities, rewritten in Rust to use a fraction of the memory.</b><br>
  44 utilities, the same settings files and the same shortcuts, in one small process.<br>
  Close PowerToys, open ToysRust, and carry on where you were.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3.6 MB</h3>of memory with 15 utilities on<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>process in the background<br><sub>PowerToys: 4 when measured</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>on disk<br><sub>PowerToys: 1,062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>utilities<br><sub>in 17 languages</sub></td>
  </tr>
</table>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/iagoesteevezz/toysRust?label=version&labelColor=232326&color=f2742e"></a>
  <a href="https://github.com/iagoesteevezz/toysRust/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/iagoesteevezz/toysRust/total?labelColor=232326&color=3d3d44"></a>
  <img alt="Windows 11 x64 and ARM64" src="https://img.shields.io/badge/Windows_11-x64_|_ARM64-3d3d44?labelColor=232326">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written_in-Rust-3d3d44?labelColor=232326&logo=rust">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Every release is scanned on VirusTotal: the reports are at the end of its notes" src="https://img.shields.io/badge/VirusTotal-every_release_scanned-3d3d44?labelColor=232326"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-3d3d44?labelColor=232326"></a>
  <a href="https://rustyard.store/apps/toysrust/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download_for_Windows-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust is free. If it is useful to you, you can support its development.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="docs/readme/tour.webp"><img alt="A tour of Settings" src="docs/readme/tour.webp" width="100%"></a><br><sub>A tour of Settings</sub></td>
    <td align="center" width="33%"><a href="docs/readme/launcher.webp"><img alt="Command Palette, as you type" src="docs/readme/launcher.webp" width="100%"></a><br><sub>Command Palette, as you type</sub></td>
    <td align="center" width="33%"><a href="docs/readme/welcome.webp"><img alt="The welcome guide" src="docs/readme/welcome.webp" width="100%"></a><br><sub>The welcome guide</sub></td>
  </tr>
</table>

> [!WARNING]
> **Windows may warn you when you open it.** SmartScreen can show "Windows protected your PC" for new programs. Choose **More info › Run anyway** if you downloaded it from this page.

> [!IMPORTANT]
> **Download ToysRust only from this repository's [Releases](https://github.com/iagoesteevezz/toysRust/releases).** GitHub shows the SHA-256 of each file next to it. Every release is scanned on VirusTotal: the reports are at the end of its notes. The installed copy updates from there too.

<table>
  <tr>
    <td width="33%" valign="top"><b>Light</b><br>A utility that is off does not exist: no memory, no hooks, no windows. Each window gives back everything it used when you close it.</td>
    <td width="33%" valign="top"><b>A drop-in replacement</b><br>It reads and writes the same settings as PowerToys. Your zones, shortcuts and remapped keys are there from the first minute, and still there if you go back.</td>
    <td width="33%" valign="top"><b>Free and private</b><br>No account, no ads, no telemetry. The installed copy asks GitHub for a new version once a day and when you open its settings. MIT licensed.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/home-dark.webp">
  <img alt="The settings window. It follows the light or dark theme of Windows." src="docs/readme/home-light.webp" width="100%">
</picture>

<sub>The settings window. It follows the light or dark theme of Windows.</sub>

## How light

<img alt="Memory at rest with the same three utilities on: ToysRust 2.6 MB; PowerToys main program 5.1 MB, Awake 15.7 MB, Always On Top 18.6 MB, Color Picker 100.9 MB, Quick Access 113.2 MB" src="docs/readme/compare-memory.webp" width="100%">

With the same three utilities on, ToysRust uses **2.6 MB of private memory** and PowerToys 253.5 MB, in five processes. With 15 utilities on, ToysRust uses 3.6 MB. In processor time there is no real difference: both programs are practically at zero when idle.

<img alt="Size on disk: ToysRust 9 MB, PowerToys 1,062 MB" src="docs/readme/compare-disk.webp" width="100%">

<details>
<summary><b>Every measurement, and how it was taken</b></summary>

PC: AMD Ryzen 5 7600X, 32 GB of memory, Windows 11 Pro. January 2027.

| Process | Private memory | Threads |
|---|---:|---:|
| **ToysRust 0.8.2**, those three utilities | **2.6 MB** | **1** |
| PowerToys 0.103, main program | 5.1 MB | 11 |
| PowerToys.AlwaysOnTop | 18.6 MB | 6 |
| PowerToys.Awake | 15.7 MB | 17 |
| PowerToys.ColorPickerUI | 100.9 MB | 50 |
| PowerToys.QuickAccess | 113.2 MB | 53 |
| ToysRust 0.3.1, 15 utilities on | 3.6 MB | 5 |

- Both with only Always On Top, Awake and Color Picker on, one after the other on the same PC, a minute after starting. The five PowerToys processes take 253.5 MB together.
- A minute after opening Color Picker once and closing it: 2.8 MB in ToysRust, 281.6 MB in PowerToys.
- ToysRust 0.3.1: the installed copy in daily use, idle for 60 s: 0 ms of processor time. Its working set, which counts memory shared with other programs, was 28.9 MB. With Settings open, that window took another 56.3 MB, until it was closed.
- Disk: the PowerToys folder on that PC had 2,929 files.

</details>

## ToysRust and PowerToys, side by side

|  | ToysRust | PowerToys |
|---|---|---|
| Memory at rest | **2.6 MB** | 254 MB |
| Background processes | **1** | Several, depending on what is on |
| Size on disk | **9 MB** | 1,062 MB |
| Settings files | The same | The same |
| Glass and acrylic windows | **Yes, adjustable** | No |
| Telemetry | **None** | Optional |
| New utilities of its own | **7** | — |

## What it does

Every utility has its section in [the guide](docs/utilities.md): shortcut, options, and how it differs from PowerToys.

**Only in ToysRust** — seven utilities PowerToys does not have: actions in the corners of the screen, a shortcut that mutes every microphone, another that changes the speakers, a border around the window you are using, your shortcuts in large letters, a shortcut that brings back the window you closed, and a shelf for what you are dragging.

<sub><a href="docs/utilities.md#hot-corners">Hot Corners</a> · <a href="docs/utilities.md#mute-microphone">Mute Microphone</a> · <a href="docs/utilities.md#audio-switch">Audio Switch</a> · <a href="docs/utilities.md#active-window">Active Window</a> · <a href="docs/utilities.md#keys-on-screen">Keys On Screen</a> · <a href="docs/utilities.md#reopen-window">Reopen Window</a> · <a href="docs/utilities.md#drop-shelf">Drop Shelf</a></sub>

**Windows** — snap them into zones, keep one on top, crop them, or open a whole desk at once.

<sub><a href="docs/utilities.md#always-on-top">Always On Top</a> · <a href="docs/utilities.md#active-window">Active Window</a> · <a href="docs/utilities.md#fancyzones">FancyZones</a> · <a href="docs/utilities.md#workspaces">Workspaces</a> · <a href="docs/utilities.md#window-hopper">Window Hopper</a> · <a href="docs/utilities.md#grab-and-move">Grab And Move</a> · <a href="docs/utilities.md#crop-and-lock">Crop And Lock</a> · <a href="docs/utilities.md#reopen-window">Reopen Window</a></sub>

**Tools** — find and launch anything, pick a color, copy text from the screen, measure, zoom and record.

<sub><a href="docs/utilities.md#command-palette">Command Palette</a> · <a href="docs/utilities.md#powertoys-run">PowerToys Run</a> · <a href="docs/utilities.md#color-picker">Color Picker</a> · <a href="docs/utilities.md#text-extractor">Text Extractor</a> · <a href="docs/utilities.md#screen-ruler">Screen Ruler</a> · <a href="docs/utilities.md#zoomit">ZoomIt</a> · <a href="docs/utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="docs/utilities.md#awake">Awake</a> · <a href="docs/utilities.md#light-switch">Light Switch</a> · <a href="docs/utilities.md#power-display">Power Display</a> · <a href="docs/utilities.md#mute-microphone">Mute Microphone</a> · <a href="docs/utilities.md#audio-switch">Audio Switch</a></sub>

**Keyboard and mouse** — remap keys, type accents, find the pointer, or control several PCs with one mouse.

<sub><a href="docs/utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="docs/utilities.md#quick-accent">Quick Accent</a> · <a href="docs/utilities.md#keys-on-screen">Keys On Screen</a> · <a href="docs/utilities.md#advanced-paste">Advanced Paste</a> · <a href="docs/utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="docs/utilities.md#find-my-mouse">Find My Mouse</a> · <a href="docs/utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="docs/utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="docs/utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="docs/utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="docs/utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="docs/utilities.md#mouse-jump">Mouse Jump</a> · <a href="docs/utilities.md#hot-corners">Hot Corners</a></sub>

**Files** — preview with a key, rename or resize in bulk, and see who has a file open.

<sub><a href="docs/utilities.md#peek">Peek</a> · <a href="docs/utilities.md#powerrename">PowerRename</a> · <a href="docs/utilities.md#image-resizer">Image Resizer</a> · <a href="docs/utilities.md#file-locksmith">File Locksmith</a> · <a href="docs/utilities.md#new">New+</a> · <a href="docs/utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="docs/utilities.md#drop-shelf">Drop Shelf</a></sub>

**System** — editors for what Windows hides away.

<sub><a href="docs/utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="docs/utilities.md#environment-variables">Environment Variables</a> · <a href="docs/utilities.md#registry-preview">Registry Preview</a> · <a href="docs/utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: layouts and the zone editor" src="docs/readme/zones.webp" width="100%"><br><sub>FancyZones: layouts and the zone editor</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: history, adjustments and formats" src="docs/readme/colors.webp" width="100%"><br><sub>Color Picker: history, adjustments and formats</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename and Peek" src="docs/readme/files.webp" width="100%"><br><sub>PowerRename and Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces and Power Display" src="docs/readme/displays.webp" width="100%"><br><sub>Workspaces and Power Display</sub></td>
  </tr>
</table>

## Install

1. Download `toysrust-…-x64.exe` (`-arm64` for a PC with an ARM processor) from the [latest release](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Close PowerToys from its tray icon, if you have it. The two do not run together.
3. Open the file. To keep it, choose **Install on this computer** in Settings › Updates.

<details>
<summary><b>Coming from PowerToys</b></summary>

- Your settings are there from the start: ToysRust uses the same folder, `%LOCALAPPDATA%\Microsoft\PowerToys`. It changes only what you change, and keeps whatever it does not know.
- You can uninstall PowerToys: that folder stays. Only Command Palette's settings go with it. To keep them, first copy what is in `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` to `%LOCALAPPDATA%\Microsoft.CmdPal`.
- You can also go back to PowerToys whenever you want, with your settings as they are.

</details>

<details>
<summary><b>Updates, silent install and uninstall</b></summary>

- It installs for your user only, without administrator rights, in `%LOCALAPPDATA%\Programs\ToysRust`, with a Start menu shortcut.
- The installed copy looks for a new version once a day and when you open its settings, and asks before installing it.
- To carry it on a USB drive, do not install it: turn on **Portable mode** in Settings › Backup and restore, and the settings go in a folder beside the program.
- From a terminal: `toysrust.exe --install`, or `toysrust.exe --install --quiet` for no questions.
- To remove it, use Windows' "Installed apps" or `toysrust.exe --uninstall`. Your settings are kept.
- It needs 64-bit Windows 11. It has not been tested on Windows 10.

</details>

## First steps

ToysRust lives in the notification area. A click on its icon opens Quick Access, with your utilities and their switches; Settings is one click further. The welcome guide explains each utility. The first time, Bricky, the brick of the logo, shows you around.

The language, English at first, is changed in Settings. So are the material of the windows (Mica, acrylic or glass), the accent color and the animations.

## Build from source

<details>
<summary><b>Building, tests and releases</b></summary>

No Visual Studio and no administrator rights needed. With [rustup](https://rustup.rs) installed:

```sh
winget install MartinStorsjo.LLVM-MinGW.UCRT
rustup toolchain install stable-x86_64-pc-windows-gnullvm
. ./env.sh                 # in Git Bash, once per terminal (PowerShell: . .\env.ps1)
cargo build --release      # target/release/toysrust.exe and toysrust_explorer.dll: keep them together
```

To try it with settings and events of its own:

```sh
target/release/toysrust.exe --settings-dir C:/path/to/a/folder
```

Its shortcuts are PowerToys' in that mode too: change them in that folder's `settings.json` files if both programs are going to be open.

`plugins/` is what runs the community plugins of PowerToys Run, in C#. It needs the .NET 10 SDK, and the program carries it only if it is told where it is:

```sh
dotnet build plugins/Host -c Release -o target/plugins
TOYSRUST_PLUGINS_DIR="$PWD/target/plugins" cargo build --release
```

#### Tests

```sh
cargo test                                                  # logic, and answers recorded from PowerToys
cargo test --release --test live -- --ignored --nocapture   # the real program on the desktop
```

- `color_oracle` compares Color Picker's formats with what the original C# returns. The program that records those answers is in `oracle/` and needs the .NET SDK.
- `zones_oracle` compares FancyZones' layouts, the zone under the pointer and the moves with the original C++ (`oracle/zones/build.sh` records them again).
- `live` takes the focus for a while. It waits until the PC has been unused for 20 s and leaves a running PowerToys alone.

`oracle/` uses a copy of PowerToys in `PowerToys/` (ignored by git), at commit `bc4e1883ba70751c937d0da3dc10166436ded72b`:

```sh
git clone https://github.com/microsoft/PowerToys
git -C PowerToys checkout bc4e1883ba70751c937d0da3dc10166436ded72b
```

#### Releases

The tag is the version (`v0.3.2`) and the file is the program with the File Explorer DLL inside, `toysrust-0.3.2-x64.exe`. [The release workflow](.github/workflows/release.yml), run by hand on the commit to release, builds it on GitHub, attests where it was built and has it scanned on VirusTotal (with the `VT_API_KEY` secret). Pushing the tag on that same commit publishes the very files that were scanned, the ones no engine flagged, with the notes of their CHANGELOG entry.

```powershell
gh workflow run release.yml --ref release/0.3.2   # and once it is done:
git tag v0.3.2; git push origin v0.3.2
gh attestation verify toysrust-0.3.2-x64.exe --repo iagoesteevezz/toysRust   # anyone can check a download
```

#### Pictures of this page

They are real windows of ToysRust, drawn off screen with made-up data. [make.py](docs/readme/make.py) says how to make them again.

</details>

<details>
<summary><b>How it works inside</b></summary>

- **One process, one message loop, one tray icon.** A utility that is off does not exist: no memory, no hooks, no windows.
- **Windows come and go.** Settings, editors and launchers are the same `.exe` started as a process of its own; all of its memory is given back when the window closes.
- **Drawn with Direct2D and Windows' Composition.** No .NET, WinUI or browser. Only Peek uses WebView2, for HTML, Markdown, PDF and SVG, if it is installed.
- **Same files, same events.** It reads and writes PowerToys' JSON files and answers to its named events. Its own options are in `ToysRust\settings.json` inside that folder.
- **How it is made.** Much of the code was written with Claude Code, working from PowerToys' source and checked against answers recorded from the original program.

| Folder | What it has |
|---|---|
| `src/modules`, `src/input` | The utilities that live in the resident process |
| `src/settings_ui`, `src/ui` | Settings, and the small window toolkit everything uses |
| `src/run`, `src/cmdpal`, `src/peek`, `src/editors`, `src/workspaces` | The utilities with windows of their own |
| `explorer` | The DLL with File Explorer's previews and thumbnails |
| `assets/lang` | The translations |
| `oracle`, `tests` | Comparison with the original program |

</details>

## Status

All 44 utilities are there, with more than 400 automated tests, some of them against answers recorded from PowerToys itself. How each one works, in detail, is in [the guide](docs/utilities.md).

Found a problem or want something? [Tell us](https://github.com/iagoesteevezz/toysRust/issues/new/choose).

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Committers and reviewers:** [iagoesteevezz](https://github.com/iagoesteevezz)
- **Approvers:** [iagoesteevezz](https://github.com/iagoesteevezz)

Every release is built from this repository by [GitHub Actions](.github/workflows/release.yml), from a tagged commit of the main branch, with a build provenance attestation, and scanned on VirusTotal before it is offered.

**Privacy.** ToysRust sends no telemetry and collects no personal data. It connects to other systems only to check this repository's releases for updates (Settings › Updates), and when you ask it to: Mouse Without Borders with the computers you connect, a web search from PowerToys Run or Command Palette, the AI service you choose in Advanced Paste (off at first), or .NET, downloaded from Microsoft the first time you add a community plugin to PowerToys Run.

## Contributors

<p align="center">Thank you to everyone who has helped make ToysRust better.</p>

<p align="center">
  <a href="https://github.com/JasimAlrawie"><img src="docs/readme/contributors/JasimAlrawie.svg" width="110" alt="Jasim Alrawie"></a>
  <a href="https://github.com/crazyro6"><img src="docs/readme/contributors/crazyro6.svg" width="110" alt="crazyro6"></a>
  <a href="https://github.com/aman-2882"><img src="docs/readme/contributors/aman-2882.svg" width="110" alt="aman-2882"></a>
  <a href="https://github.com/imissapixel"><img src="docs/readme/contributors/imissapixel.svg" width="110" alt="Fernando Pereira"></a>
  <a href="https://github.com/MaelDLO"><img src="docs/readme/contributors/MaelDLO.svg" width="110" alt="MaelDLO"></a>
  <a href="https://github.com/DrM7md"><img src="docs/readme/contributors/DrM7md.svg" width="110" alt="DrM7md"></a>
</p>

## Thanks

To the [PowerToys](https://github.com/microsoft/PowerToys) team and community, whose work this is a port of.

## Writing about ToysRust

Articles, videos and posts are welcome, no need to ask. You can use the name, the logo and the pictures of this page. Please:

- credit **Iago Estévez** as the developer,
- link to the [official website](https://toysrust.iagoestevez.com/) or to [this repository](https://github.com/iagoesteevezz/toysRust),
- send people to the [official downloads](https://github.com/iagoesteevezz/toysRust/releases/latest), not to copies on other sites.

## License

[MIT](LICENSE). Parts are ported from PowerToys, © Microsoft Corporation, also MIT: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). ToysRust is an independent project, not affiliated with Microsoft.
