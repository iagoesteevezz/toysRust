<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <b>Deutsch</b> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: Die PowerToys-Werkzeuge, neu in Rust geschrieben, mit einem Bruchteil des Speichers." src="cover.webp" width="100%">

<p align="center">
  <b>Die PowerToys-Werkzeuge, neu in Rust geschrieben, mit einem Bruchteil des Speichers.</b><br>
  44 Werkzeuge, dieselben Einstellungsdateien und dieselben Tastenkürzel, in einem kleinen Prozess.<br>
  PowerToys schließen, ToysRust öffnen und weitermachen.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3,6 MB</h3>Speicher mit 15 aktiven Werkzeugen<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>Prozess im Hintergrund<br><sub>PowerToys: 4 bei der Messung</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>auf der Festplatte<br><sub>PowerToys: 1.062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>Werkzeuge<br><sub>in 17 Sprachen</sub></td>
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
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Für Windows herunterladen" src="https://img.shields.io/badge/Für_Windows_herunterladen-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=de"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust ist kostenlos. Wenn es Ihnen nützt, können Sie die Entwicklung unterstützen.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="Ein Rundgang durch die Einstellungen" src="tour.webp" width="100%"></a><br><sub>Ein Rundgang durch die Einstellungen</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="Command Palette beim Tippen" src="launcher.webp" width="100%"></a><br><sub>Command Palette beim Tippen</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="Die Willkommenstour" src="welcome.webp" width="100%"></a><br><sub>Die Willkommenstour</sub></td>
  </tr>
</table>

> [!WARNING]
> **Windows warnt möglicherweise beim Öffnen.** Bei neuen Programmen kann SmartScreen „Der Computer wurde durch Windows geschützt“ anzeigen. Wählen Sie **Weitere Informationen › Trotzdem ausführen**, wenn Sie es von dieser Seite haben.

> [!IMPORTANT]
> **Laden Sie ToysRust nur aus den [Releases](https://github.com/iagoesteevezz/toysRust/releases) dieses Repositorys.** GitHub zeigt neben jeder Datei ihren SHA-256. Jedes Release wird auf VirusTotal geprüft: Die Berichte stehen am Ende seiner Notizen. Auch die installierte Kopie aktualisiert sich von dort.

<table>
  <tr>
    <td width="33%" valign="top"><b>Leicht</b><br>Ein ausgeschaltetes Werkzeug existiert nicht: kein Speicher, keine Hooks, keine Fenster. Jedes Fenster gibt beim Schließen alles zurück.</td>
    <td width="33%" valign="top"><b>Direkter Ersatz</b><br>Es liest und schreibt dieselben Einstellungen wie PowerToys. Zonen, Kürzel und neu belegte Tasten sind sofort da, und bleiben es, wenn Sie zurückwechseln.</td>
    <td width="33%" valign="top"><b>Frei und privat</b><br>Kein Konto, keine Werbung, keine Telemetrie. Die installierte Kopie fragt einmal am Tag und beim Öffnen der Einstellungen bei GitHub nach einer neuen Version. MIT-Lizenz.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="Das Einstellungsfenster. Es folgt dem hellen oder dunklen Design von Windows." src="home-light.webp" width="100%">
</picture>

<sub>Das Einstellungsfenster. Es folgt dem hellen oder dunklen Design von Windows.</sub>

## Wie leicht

<img alt="Speicher im Leerlauf mit denselben drei Werkzeugen: ToysRust 2,6 MB; PowerToys Hauptprogramm 5,1 MB, Awake 15,7 MB, Always On Top 18,6 MB, Color Picker 100,9 MB, Quick Access 113,2 MB" src="compare-memory.webp" width="100%">

Mit denselben drei aktiven Werkzeugen braucht ToysRust **2,6 MB privaten Speicher** und PowerToys 253,5 MB, in fünf Prozessen. Mit 15 aktiven Werkzeugen sind es bei ToysRust 3,6 MB. Bei der Prozessorzeit gibt es keinen echten Unterschied: Im Leerlauf liegen beide praktisch bei null.

<img alt="Größe auf der Festplatte: ToysRust 9 MB, PowerToys 1.062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>Alle Messungen und wie sie entstanden</b></summary>

PC: AMD Ryzen 5 7600X, 32 GB Speicher, Windows 11 Pro. Januar 2027.

| Prozess | Privater Speicher | Threads |
|---|---:|---:|
| **ToysRust 0.8.2**, diese drei Werkzeuge | **2,6 MB** | **1** |
| PowerToys 0.103, Hauptprogramm | 5,1 MB | 11 |
| PowerToys.AlwaysOnTop | 18,6 MB | 6 |
| PowerToys.Awake | 15,7 MB | 17 |
| PowerToys.ColorPickerUI | 100,9 MB | 50 |
| PowerToys.QuickAccess | 113,2 MB | 53 |
| ToysRust 0.3.1, 15 Werkzeuge aktiv | 3,6 MB | 5 |

- Beide nur mit Always On Top, Awake und Color Picker, nacheinander auf demselben PC, eine Minute nach dem Start. Die fünf Prozesse von PowerToys belegen zusammen 253,5 MB.
- Eine Minute, nachdem Color Picker einmal geöffnet und geschlossen wurde: 2,8 MB bei ToysRust, 281,6 MB bei PowerToys.
- ToysRust 0.3.1: die installierte Kopie im täglichen Gebrauch, 60 s im Leerlauf: 0 ms Prozessorzeit. Der Arbeitssatz, der auch mit anderen Programmen geteilten Speicher zählt, lag bei 28,9 MB. Offene Einstellungen belegten bis zum Schließen weitere 56,3 MB.
- Festplatte: Der PowerToys-Ordner auf diesem PC hatte 2.929 Dateien.

</details>

## ToysRust und PowerToys im Vergleich

|  | ToysRust | PowerToys |
|---|---|---|
| Speicher im Leerlauf | **2,6 MB** | 254 MB |
| Hintergrundprozesse | **1** | Mehrere, je nach aktiven Werkzeugen |
| Größe auf der Festplatte | **9 MB** | 1.062 MB |
| Einstellungsdateien | Dieselben | Dieselben |
| Fenster aus Glas und Acryl | **Ja, einstellbar** | Nein |
| Telemetrie | **Keine** | Optional |
| Eigene neue Werkzeuge | **7** | — |

## Was es kann

Jedes Werkzeug hat einen Abschnitt in [der Anleitung](../utilities.md) (auf Englisch): Kürzel, Optionen und Unterschiede zu PowerToys.

**Nur in ToysRust** — sieben Werkzeuge, die PowerToys nicht hat: Aktionen in den Bildschirmecken, ein Kürzel, das alle Mikrofone stummschaltet, eines, das die Lautsprecher wechselt, ein Rahmen um das Fenster, das Sie gerade verwenden, Ihre Tastenkürzel in großer Schrift, ein Kürzel, das das zuletzt geschlossene Fenster zurückholt, und eine Ablage für das, was Sie gerade ziehen.

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Fenster** — in Zonen einrasten, eines im Vordergrund halten, zuschneiden oder einen ganzen Arbeitsplatz auf einmal öffnen.

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**Hilfsmittel** — alles finden und starten, Farben aufnehmen, Text vom Bildschirm kopieren, messen, zoomen und aufnehmen.

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**Tastatur und Maus** — Tasten neu belegen, Akzente tippen, den Zeiger finden oder mehrere PCs mit einer Maus steuern.

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**Dateien** — Vorschau per Taste, viele Dateien umbenennen oder skalieren und sehen, wer eine Datei offen hält.

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**System** — Editoren für das, was Windows versteckt.

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: Layouts und der Zoneneditor" src="zones.webp" width="100%"><br><sub>FancyZones: Layouts und der Zoneneditor</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: Verlauf, Anpassung und Formate" src="colors.webp" width="100%"><br><sub>Color Picker: Verlauf, Anpassung und Formate</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename und Peek" src="files.webp" width="100%"><br><sub>PowerRename und Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces und Power Display" src="displays.webp" width="100%"><br><sub>Workspaces und Power Display</sub></td>
  </tr>
</table>

## Installieren

1. Laden Sie `toysrust-…-x64.exe` (`-arm64` für einen PC mit ARM-Prozessor) aus der [neuesten Version](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Schließen Sie PowerToys über sein Symbol im Infobereich, falls vorhanden. Beide laufen nicht gleichzeitig.
3. Öffnen Sie die Datei. Um sie zu behalten, wählen Sie **Install on this computer** unter Settings › Updates (die Oberfläche startet auf Englisch).

<details>
<summary><b>Wenn Sie von PowerToys kommen</b></summary>

- Ihre Einstellungen sind von Anfang an da: ToysRust nutzt denselben Ordner, `%LOCALAPPDATA%\Microsoft\PowerToys`. Es ändert nur, was Sie ändern, und behält alles, was es nicht kennt.
- Sie können PowerToys deinstallieren: Der Ordner bleibt. Nur die Einstellungen von Command Palette gehen mit. Um sie zu behalten, kopieren Sie vorher den Inhalt von `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` nach `%LOCALAPPDATA%\Microsoft.CmdPal`.
- Sie können auch jederzeit zu PowerToys zurückkehren, mit Ihren Einstellungen, wie sie sind.

</details>

<details>
<summary><b>Updates, stille Installation und Deinstallation</b></summary>

- Installiert wird nur für Ihren Benutzer, ohne Administratorrechte, in `%LOCALAPPDATA%\Programs\ToysRust`, mit Verknüpfung im Startmenü.
- Die installierte Kopie sucht einmal am Tag und beim Öffnen der Einstellungen nach einer neuen Version und fragt vor der Installation.
- Für den USB-Stick nicht installieren, sondern den **Portable-Modus** unter Settings › Backup and restore einschalten: Die Einstellungen liegen dann in einem Ordner neben dem Programm.
- Im Terminal: `toysrust.exe --install`, oder `toysrust.exe --install --quiet` ohne Fragen.
- Entfernen: über „Installierte Apps“ in Windows oder mit `toysrust.exe --uninstall`. Ihre Einstellungen bleiben erhalten.
- Nötig ist Windows 11 mit 64 Bit. Unter Windows 10 wurde es nicht getestet.

</details>

## Erste Schritte

ToysRust sitzt im Infobereich. Ein Klick auf das Symbol öffnet den Schnellzugriff mit Ihren Werkzeugen und deren Schaltern; die Einstellungen sind einen Klick weiter. Die Willkommenstour erklärt jedes Werkzeug. Beim ersten Mal führt Sie Bricky, der Stein aus dem Logo, herum.

Die Sprache, zu Beginn Englisch, ändern Sie unter Settings, ebenso das Material der Fenster (Mica, Acryl oder Glas), die Akzentfarbe und die Animationen.

## Stand

Alle 44 Werkzeuge sind da, mit über 400 automatischen Tests, einige davon gegen aufgezeichnete Antworten von PowerToys selbst. Wie jedes im Detail funktioniert, steht in [der Anleitung](../utilities.md).

Ein Problem oder ein Wunsch? [Schreiben Sie uns](https://github.com/iagoesteevezz/toysRust/issues/new/choose). Zum Selbstkompilieren siehe das [englische README](../../README.md#build-from-source).

## Dank

An das Team und die Community von [PowerToys](https://github.com/microsoft/PowerToys), deren Arbeit hier portiert wurde, und an [rustyfiles](https://github.com/gelenmedya/rustyfiles), das unsere Einstellungen und dieses README inspiriert hat.

## Über ToysRust berichten

Artikel, Videos und Beiträge sind willkommen, ohne vorher zu fragen. Name, Logo und Bilder dieser Seite dürfen verwendet werden. Bitte:

- **Iago Estévez** als Entwickler nennen,
- auf die [offizielle Website](https://toysrust.iagoestevez.com/) oder [dieses Repository](https://github.com/iagoesteevezz/toysRust) verlinken,
- auf die [offiziellen Downloads](https://github.com/iagoesteevezz/toysRust/releases/latest) verweisen, nicht auf Kopien auf anderen Seiten.

## Lizenz

[MIT](../../LICENSE). Teile sind aus PowerToys portiert, © Microsoft Corporation, ebenfalls MIT: siehe [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md). ToysRust ist ein unabhängiges Projekt ohne Verbindung zu Microsoft.
