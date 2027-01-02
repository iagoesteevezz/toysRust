<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <b>日本語</b> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: PowerToys のユーティリティを Rust で書き直し、メモリ使用量をごくわずかに。" src="cover.webp" width="100%">

<p align="center">
  <b>PowerToys のユーティリティを Rust で書き直し、メモリ使用量をごくわずかに。</b><br>
  44 のユーティリティ、同じ設定ファイル、同じショートカットを、小さな 1 つのプロセスで。<br>
  PowerToys を閉じて ToysRust を開けば、そのまま続けられます。
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3.6 MB</h3>15 個のユーティリティ有効時のメモリ<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>バックグラウンドのプロセス<br><sub>PowerToys: 測定時 4</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>ディスク使用量<br><sub>PowerToys: 1,062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>ユーティリティ<br><sub>17 言語に対応</sub></td>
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
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Windows 版をダウンロード" src="https://img.shields.io/badge/Windows_版をダウンロード-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=ja"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust は無料です。お役に立ちましたら、開発をご支援ください。</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="設定画面のツアー" src="tour.webp" width="100%"></a><br><sub>設定画面のツアー</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="入力に応じて絞り込む Command Palette" src="launcher.webp" width="100%"></a><br><sub>入力に応じて絞り込む Command Palette</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="ようこそガイド" src="welcome.webp" width="100%"></a><br><sub>ようこそガイド</sub></td>
  </tr>
</table>

> [!WARNING]
> **開くときに Windows の警告が出ることがあります。** 新しいプログラムでは、SmartScreen が「Windows によって PC が保護されました」と表示する場合があります。このページからダウンロードしたものであれば、**詳細情報 › 実行** を選んでください。

> [!IMPORTANT]
> **ToysRust は必ずこのリポジトリの [Releases](https://github.com/iagoesteevezz/toysRust/releases) からダウンロードしてください。** GitHub では各ファイルの横に SHA-256 が表示されます。各リリースは VirusTotal でスキャンされ、その結果はリリースノートの最後にあります。インストール済みの ToysRust もここから更新されます。

<table>
  <tr>
    <td width="33%" valign="top"><b>軽い</b><br>オフのユーティリティは存在しないのと同じです。メモリもフックもウィンドウも使いません。ウィンドウは閉じると使っていたものをすべて返します。</td>
    <td width="33%" valign="top"><b>そのまま置き換え</b><br>PowerToys と同じ設定を読み書きします。ゾーン、ショートカット、キーの再割り当ては最初からそのまま使え、PowerToys に戻しても残ります。</td>
    <td width="33%" valign="top"><b>無料でプライベート</b><br>アカウントも広告もテレメトリもありません。インストール済みの場合のみ、1 日 1 回と設定を開いたときに GitHub に新しいバージョンを確認します。MIT ライセンス。</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="設定ウィンドウ。Windows のライト/ダークテーマに従います。" src="home-light.webp" width="100%">
</picture>

<sub>設定ウィンドウ。Windows のライト/ダークテーマに従います。</sub>

## どれだけ軽いか

<img alt="同じ 3 個のユーティリティでのアイドル時のメモリ: ToysRust 2.6 MB、PowerToys 本体 5.1 MB、Awake 15.7 MB、Always On Top 18.6 MB、Color Picker 100.9 MB、Quick Access 113.2 MB" src="compare-memory.webp" width="100%">

同じ 3 個のユーティリティを有効にすると、ToysRust は **2.6 MB のプライベートメモリ**、PowerToys は 5 つのプロセスで 253.5 MB を使います。15 個を有効にした ToysRust は 3.6 MB です。CPU 時間には実質的な差はなく、アイドル時はどちらもほぼゼロです。

<img alt="ディスク使用量: ToysRust 9 MB、PowerToys 1,062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>すべての測定結果と測定方法</b></summary>

PC: AMD Ryzen 5 7600X、メモリ 32 GB、Windows 11 Pro。2027 年 1 月。

| プロセス | プライベートメモリ | スレッド |
|---|---:|---:|
| **ToysRust 0.8.2**、この 3 個 | **2.6 MB** | **1** |
| PowerToys 0.103 本体 | 5.1 MB | 11 |
| PowerToys.AlwaysOnTop | 18.6 MB | 6 |
| PowerToys.Awake | 15.7 MB | 17 |
| PowerToys.ColorPickerUI | 100.9 MB | 50 |
| PowerToys.QuickAccess | 113.2 MB | 53 |
| ToysRust 0.3.1(15 個有効) | 3.6 MB | 5 |

- どちらも Always On Top、Awake、Color Picker だけを有効にし、同じ PC で順番に、起動の 1 分後に測定。PowerToys の 5 つのプロセスは合計 253.5 MB です。
- Color Picker を一度開いて閉じた 1 分後: ToysRust 2.8 MB、PowerToys 281.6 MB。
- ToysRust 0.3.1: 日常的に使っているインストール版を 60 秒アイドルで測定し、CPU 時間は 0 ms。他のプログラムと共有するメモリも含むワーキングセットは 28.9 MB でした。設定を開いている間は、そのウィンドウが閉じるまで別に 56.3 MB を使います。
- ディスク: その PC の PowerToys フォルダーには 2,929 個のファイルがありました。

</details>

## ToysRust と PowerToys の比較

|  | ToysRust | PowerToys |
|---|---|---|
| アイドル時のメモリ | **2.6 MB** | 254 MB |
| バックグラウンドのプロセス | **1** | 有効な機能に応じて複数 |
| ディスク使用量 | **9 MB** | 1,062 MB |
| 設定ファイル | 同じ | 同じ |
| ガラスとアクリルのウィンドウ | **あり(調整可能)** | なし |
| テレメトリ | **なし** | 任意 |
| 独自の新しいユーティリティ | **7** | — |

## できること

各ユーティリティのショートカット、オプション、PowerToys との違いは[ガイド](../utilities.md)(英語)にあります。

**ToysRust だけの機能** — PowerToys にはない 7 つのユーティリティ:画面の四隅への操作の割り当て、すべてのマイクをミュートするショートカット、スピーカーを切り替えるショートカット、使用中のウィンドウを囲む枠、押したショートカットの大きな文字表示、閉じたウィンドウを開き直すショートカット、ドラッグ中のものを置いておける棚。

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**ウィンドウ** — ゾーンに並べる、常に手前に表示する、切り抜く、作業環境をまとめて開く。

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**ツール** — 何でも検索して起動、色の取得、画面の文字のコピー、計測、拡大、録画。

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**キーボードとマウス** — キーの再割り当て、アクセント記号の入力、ポインターの発見、1 つのマウスで複数の PC を操作。

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**ファイル** — キー 1 つでプレビュー、一括での名前変更やサイズ変更、ファイルを開いているプロセスの確認。

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**システム** — Windows の奥にある設定のためのエディター。

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: レイアウトとゾーンエディター" src="zones.webp" width="100%"><br><sub>FancyZones: レイアウトとゾーンエディター</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: 履歴、調整、形式" src="colors.webp" width="100%"><br><sub>Color Picker: 履歴、調整、形式</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename と Peek" src="files.webp" width="100%"><br><sub>PowerRename と Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces と Power Display" src="displays.webp" width="100%"><br><sub>Workspaces と Power Display</sub></td>
  </tr>
</table>

## インストール

1. [最新リリース](https://github.com/iagoesteevezz/toysRust/releases/latest)から `toysrust-…-x64.exe`(ARM プロセッサの PC では `-arm64`) をダウンロードします。
2. PowerToys を使っている場合は、通知領域のアイコンから終了します。2 つは同時に動きません。
3. ファイルを開きます。インストールするには Settings › Updates の **Install on this computer** を選びます(最初の表示は英語です)。

<details>
<summary><b>PowerToys から移る場合</b></summary>

- 設定は最初からそのまま使えます。ToysRust は同じフォルダー `%LOCALAPPDATA%\Microsoft\PowerToys` を使います。変更するのはあなたが変えた項目だけで、知らない項目はそのまま残します。
- PowerToys はアンインストールできます。このフォルダーは残ります。消えるのは Command Palette の設定だけです。残すには、先に `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` の中身を `%LOCALAPPDATA%\Microsoft.CmdPal` にコピーしてください。
- いつでも今の設定のまま PowerToys に戻れます。

</details>

<details>
<summary><b>更新、サイレントインストール、アンインストール</b></summary>

- 管理者権限なしで、自分のユーザーだけに `%LOCALAPPDATA%\Programs\ToysRust` へインストールされ、スタートメニューにショートカットが作られます。
- インストール版は 1 日 1 回と設定を開いたときに新しいバージョンを確認し、インストール前に確認を求めます。
- USB メモリで持ち運ぶ場合はインストールせず、Settings › Backup and restore で**ポータブル モード**をオンにします。設定はプログラムの横のフォルダーに保存されます。
- ターミナルから: `toysrust.exe --install`、質問なしなら `toysrust.exe --install --quiet`。
- 削除は Windows の「インストールされているアプリ」または `toysrust.exe --uninstall` で行います。設定は残ります。
- 64 ビット版の Windows 11 が必要です。Windows 10 では未確認です。

</details>

## はじめに

ToysRust は通知領域に常駐します。アイコンをクリックするとクイックアクセスが開き、ユーティリティとそのスイッチが並びます。設定はそこからもう 1 クリックです。ようこそガイドが各ユーティリティを説明します。初回は、ロゴのブロック Bricky が案内します。

最初は英語の表示言語は、Settings で日本語に変更できます。ウィンドウの素材(Mica、アクリル、ガラス)、アクセントカラー、アニメーションも同じ場所で選べます。

## 現状

44 のユーティリティはすべて揃っており、400 を超える自動テストがあります。一部は PowerToys 自体から記録した結果と照合しています。各ユーティリティの詳しい動作は[ガイド](../utilities.md)にあります。

問題や要望があれば[お知らせください](https://github.com/iagoesteevezz/toysRust/issues/new/choose)。自分でビルドする方法は[英語の README](../../README.md#build-from-source) を参照してください。

## 謝辞

移植元である [PowerToys](https://github.com/microsoft/PowerToys) のチームとコミュニティ、そして設定画面とこの README の着想を与えてくれた [rustyfiles](https://github.com/gelenmedya/rustyfiles) に感謝します。

## ToysRust を紹介する方へ

記事、動画、投稿は歓迎です。許可を取る必要はありません。名前、ロゴ、このページの画像を使用できます。次の点をお願いします。

- 開発者として **Iago Estévez** の名前を記載する
- [公式サイト](https://toysrust.iagoestevez.com/)または[このリポジトリ](https://github.com/iagoesteevezz/toysRust)へのリンクを載せる
- 他サイトのコピーではなく、[公式ダウンロード](https://github.com/iagoesteevezz/toysRust/releases/latest)を案内する

## ライセンス

[MIT](../../LICENSE)。一部は PowerToys(© Microsoft Corporation、同じく MIT)からの移植です。[THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md) を参照してください。ToysRust は独立したプロジェクトで、Microsoft とは関係ありません。
