<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <b>简体中文</b>
</p>

<img alt="ToysRust: 用 Rust 重写的 PowerToys 实用工具，只占用极少的内存。" src="cover.webp" width="100%">

<p align="center">
  <b>用 Rust 重写的 PowerToys 实用工具，只占用极少的内存。</b><br>
  44 个实用工具，相同的设置文件，相同的快捷键，只用一个小巧的进程。<br>
  关闭 PowerToys，打开 ToysRust，接着用就行。
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3.6 MB</h3>启用 15 个工具时的内存<br><sub>PowerToys:254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>个后台进程<br><sub>PowerToys：测量时为 4 个</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>磁盘占用<br><sub>PowerToys:1,062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>个实用工具<br><sub>支持 17 种语言</sub></td>
  </tr>
</table>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/iagoesteevezz/toysRust?label=version&labelColor=232326&color=f2742e"></a>
  <a href="https://github.com/iagoesteevezz/toysRust/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/iagoesteevezz/toysRust/total?labelColor=232326&color=3d3d44"></a>
  <img alt="Windows 11 x64 and ARM64" src="https://img.shields.io/badge/Windows_11-x64_|_ARM64-3d3d44?labelColor=232326">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written_in-Rust-3d3d44?labelColor=232326&logo=rust">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Every release is scanned on VirusTotal: the reports are at the end of its notes" src="https://img.shields.io/badge/VirusTotal-every_release_scanned-3d3d44?labelColor=232326"></a>
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-3d3d44?labelColor=232326"></a>
  <a href="https://rustyard.store/apps/toysrust/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="下载 Windows 版" src="https://img.shields.io/badge/下载_Windows_版-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=zh-CN"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust 是免费的。如果它对你有用，欢迎支持它的开发。</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="设置窗口导览" src="tour.webp" width="100%"></a><br><sub>设置窗口导览</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="边输入边搜索的 Command Palette" src="launcher.webp" width="100%"></a><br><sub>边输入边搜索的 Command Palette</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="欢迎指南" src="welcome.webp" width="100%"></a><br><sub>欢迎指南</sub></td>
  </tr>
</table>

> [!WARNING]
> **打开时 Windows 可能会发出警告。** 对于新程序，SmartScreen 可能会显示“Windows 已保护你的电脑”。如果你是从本页面下载的，请选择**更多信息 › 仍要运行**。

> [!IMPORTANT]
> **请只从本仓库的 [Releases](https://github.com/iagoesteevezz/toysRust/releases) 下载 ToysRust。** GitHub 会在每个文件旁显示其 SHA-256。每个版本都经过 VirusTotal 扫描，报告附在其发布说明末尾。已安装的版本也从那里更新。

<table>
  <tr>
    <td width="33%" valign="top"><b>轻量</b><br>关闭的工具等于不存在：不占内存，没有钩子，没有窗口。每个窗口关闭后都会释放它用过的一切。</td>
    <td width="33%" valign="top"><b>直接替代</b><br>读写与 PowerToys 相同的设置。你的区域、快捷键和重映射的按键从一开始就在，换回去也仍然在。</td>
    <td width="33%" valign="top"><b>免费且私密</b><br>没有账户，没有广告，没有遥测。已安装的版本每天一次以及打开设置时向 GitHub 查询新版本。MIT 许可证。</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="设置窗口，跟随 Windows 的浅色或深色主题。" src="home-light.webp" width="100%">
</picture>

<sub>设置窗口，跟随 Windows 的浅色或深色主题。</sub>

## 有多轻

<img alt="启用相同三个工具时的空闲内存：ToysRust 2.6 MB；PowerToys 主程序 5.1 MB，Awake 15.7 MB，Always On Top 18.6 MB，Color Picker 100.9 MB，Quick Access 113.2 MB" src="compare-memory.webp" width="100%">

启用相同的三个工具时，ToysRust 占用 **2.6 MB 专用内存**，PowerToys 的五个进程共占用 253.5 MB。启用 15 个工具时，ToysRust 占用 3.6 MB。处理器时间没有实质差别：空闲时两者都几乎为零。

<img alt="磁盘占用：ToysRust 9 MB,PowerToys 1,062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>全部测量结果及测量方法</b></summary>

电脑：AMD Ryzen 5 7600X,32 GB 内存，Windows 11 Pro。2027 年 1 月。

| 进程 | 专用内存 | 线程 |
|---|---:|---:|
| **ToysRust 0.8.2**，这三个工具 | **2.6 MB** | **1** |
| PowerToys 0.103 主程序 | 5.1 MB | 11 |
| PowerToys.AlwaysOnTop | 18.6 MB | 6 |
| PowerToys.Awake | 15.7 MB | 17 |
| PowerToys.ColorPickerUI | 100.9 MB | 50 |
| PowerToys.QuickAccess | 113.2 MB | 53 |
| ToysRust 0.3.1，启用 15 个工具 | 3.6 MB | 5 |

- 两者都只启用 Always On Top、Awake 和 Color Picker，在同一台电脑上先后测量，启动一分钟后读数。PowerToys 的五个进程共占用 253.5 MB。
- 打开并关闭一次 Color Picker 一分钟后：ToysRust 为 2.8 MB，PowerToys 为 281.6 MB。
- ToysRust 0.3.1：日常使用中的已安装版本，空闲 60 秒，处理器时间 0 ms。其工作集（包含与其他程序共享的内存）为 28.9 MB。打开设置时，该窗口另占 56.3 MB，关闭后释放。
- 磁盘：该电脑上的 PowerToys 文件夹有 2,929 个文件。

</details>

## ToysRust 与 PowerToys 对比

|  | ToysRust | PowerToys |
|---|---|---|
| 空闲内存 | **2.6 MB** | 254 MB |
| 后台进程 | **1 个** | 多个，取决于启用的工具 |
| 磁盘占用 | **9 MB** | 1,062 MB |
| 设置文件 | 相同 | 相同 |
| 玻璃和亚克力窗口 | **有，可调节** | 无 |
| 遥测 | **无** | 可选 |
| 独有的新工具 | **7** | — |

## 功能

每个工具在[指南](../utilities.md)（英文）中都有一节：快捷键、选项以及与 PowerToys 的区别。

**ToysRust 独有** —— PowerToys 没有的七个工具：屏幕四角触发操作、一键静音所有麦克风、一键切换扬声器、给正在使用的窗口加边框、用大字显示按下的快捷键、一键恢复刚关闭的窗口、暂放拖动内容的置物架。

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**窗口** — 吸附到区域，置顶，裁剪，或一次打开整套工作环境。

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**工具** — 查找并启动任何内容，取色，复制屏幕上的文字，测量，放大和录制。

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**键盘和鼠标** — 重映射按键，输入重音字符，找到指针，或用一个鼠标控制多台电脑。

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**文件** — 一键预览，批量重命名或调整大小，查看谁正在占用文件。

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**系统** — 用于编辑 Windows 深处设置的编辑器。

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones：布局和区域编辑器" src="zones.webp" width="100%"><br><sub>FancyZones：布局和区域编辑器</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker：历史记录、调整和格式" src="colors.webp" width="100%"><br><sub>Color Picker：历史记录、调整和格式</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename 和 Peek" src="files.webp" width="100%"><br><sub>PowerRename 和 Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces 和 Power Display" src="displays.webp" width="100%"><br><sub>Workspaces 和 Power Display</sub></td>
  </tr>
</table>

## 安装

1. 从[最新版本](https://github.com/iagoesteevezz/toysRust/releases/latest)下载 `toysrust-…-x64.exe`(ARM 处理器的电脑请选择 `-arm64`)。
2. 如果装有 PowerToys，请从通知区域图标退出它。两者不能同时运行。
3. 打开该文件。若要安装，请在 Settings › Updates 中选择 **Install on this computer**（界面初始为英文）。

<details>
<summary><b>从 PowerToys 迁移</b></summary>

- 你的设置从一开始就在：ToysRust 使用同一个文件夹 `%LOCALAPPDATA%\Microsoft\PowerToys`。它只更改你更改的内容，并保留它不认识的内容。
- 你可以卸载 PowerToys：该文件夹会保留，只有 Command Palette 的设置会随之删除。若要保留，请先将 `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` 中的内容复制到 `%LOCALAPPDATA%\Microsoft.CmdPal`。
- 你也可以随时带着现有设置回到 PowerToys。

</details>

<details>
<summary><b>更新、静默安装和卸载</b></summary>

- 只为当前用户安装，无需管理员权限，位于 `%LOCALAPPDATA%\Programs\ToysRust`,并在“开始”菜单中创建快捷方式。
- 已安装的版本每天一次以及打开设置时检查新版本，安装前会先询问。
- 要放在 U 盘上随身携带，请不要安装：在 Settings › Backup and restore 中打开**便携模式**，设置会保存在程序旁边的文件夹里。
- 在终端中：`toysrust.exe --install`;不询问则用 `toysrust.exe --install --quiet`。
- 卸载：使用 Windows 的“已安装的应用”或 `toysrust.exe --uninstall`。你的设置会保留。
- 需要 64 位 Windows 11。未在 Windows 10 上测试。

</details>

## 快速上手

ToysRust 位于通知区域。点击图标会打开快速访问，其中有你的工具及其开关；再点一下即可进入设置。欢迎指南会介绍每个工具。首次使用时，徽标上的积木 Bricky 会带你参观。

界面语言初始为英文，可在 Settings 中改为简体中文。窗口材质（Mica、亚克力或玻璃）、强调色和动画也在那里设置。

## 现状

44 个工具均已具备，并有超过 400 项自动测试，其中一些与从 PowerToys 本身记录的结果进行了比对。各工具的详细说明见[指南](../utilities.md)。

发现问题或有想法？[告诉我们](https://github.com/iagoesteevezz/toysRust/issues/new/choose)。如需自行编译，请参阅[英文 README](../../README.md#build-from-source)。

## 致谢

感谢 [PowerToys](https://github.com/microsoft/PowerToys) 团队和社区，本项目移植自他们的成果；也感谢 [rustyfiles](https://github.com/gelenmedya/rustyfiles),它启发了我们的设置窗口和这份 README。

## 介绍 ToysRust

欢迎撰写文章、制作视频和发布帖子，无需事先询问。你可以使用本页的名称、徽标和图片。请：

- 注明开发者 **Iago Estévez**；
- 附上[官方网站](https://toysrust.iagoestevez.com/)或[本仓库](https://github.com/iagoesteevezz/toysRust)的链接；
- 引导读者前往[官方下载页面](https://github.com/iagoesteevezz/toysRust/releases/latest)，而不是其他网站上的副本。

## 许可证

[MIT](../../LICENSE)。部分内容移植自 PowerToys（© Microsoft Corporation，同为 MIT 许可）:见 [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md)。ToysRust 是独立项目，与 Microsoft 无关。
