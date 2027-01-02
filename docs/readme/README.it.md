<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <b>Italiano</b> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: Le utilità di PowerToys, riscritte in Rust per usare una minima parte della memoria." src="cover.webp" width="100%">

<p align="center">
  <b>Le utilità di PowerToys, riscritte in Rust per usare una minima parte della memoria.</b><br>
  44 utilità, gli stessi file di impostazioni e le stesse scorciatoie, in un solo piccolo processo.<br>
  Chiudi PowerToys, apri ToysRust e riprendi da dove eri.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3,6 MB</h3>di memoria con 15 utilità attive<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>processo in background<br><sub>PowerToys: 4 durante la misura</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>su disco<br><sub>PowerToys: 1.062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>utilità<br><sub>in 17 lingue</sub></td>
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
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Scarica per Windows" src="https://img.shields.io/badge/Scarica_per_Windows-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=it"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust è gratuito. Se ti è utile, puoi sostenerne lo sviluppo.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="Un giro nelle impostazioni" src="tour.webp" width="100%"></a><br><sub>Un giro nelle impostazioni</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="Command Palette mentre scrivi" src="launcher.webp" width="100%"></a><br><sub>Command Palette mentre scrivi</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="La guida di benvenuto" src="welcome.webp" width="100%"></a><br><sub>La guida di benvenuto</sub></td>
  </tr>
</table>

> [!WARNING]
> **Windows potrebbe avvisarti all’apertura.** Con i programmi nuovi SmartScreen può mostrare «PC protetto da Windows». Scegli **Ulteriori informazioni › Esegui comunque** se lo hai scaricato da questa pagina.

> [!IMPORTANT]
> **Scarica ToysRust solo dalle [Releases](https://github.com/iagoesteevezz/toysRust/releases) di questo repository.** GitHub mostra lo SHA-256 accanto a ogni file. Ogni versione viene analizzata su VirusTotal: i rapporti sono alla fine delle sue note. Anche la copia installata si aggiorna da lì.

<table>
  <tr>
    <td width="33%" valign="top"><b>Leggero</b><br>Un’utilità disattivata non esiste: niente memoria, hook o finestre. Ogni finestra restituisce tutto ciò che usava quando la chiudi.</td>
    <td width="33%" valign="top"><b>Sostituto diretto</b><br>Legge e scrive le stesse impostazioni di PowerToys. Zone, scorciatoie e tasti rimappati ci sono dal primo minuto, e restano se torni indietro.</td>
    <td width="33%" valign="top"><b>Gratuito e privato</b><br>Nessun account, pubblicità o telemetria. La copia installata chiede a GitHub una volta al giorno e all’apertura delle impostazioni se c’è una nuova versione. Licenza MIT.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="La finestra delle impostazioni. Segue il tema chiaro o scuro di Windows." src="home-light.webp" width="100%">
</picture>

<sub>La finestra delle impostazioni. Segue il tema chiaro o scuro di Windows.</sub>

## Quanto è leggero

<img alt="Memoria a riposo con le stesse tre utilità: ToysRust 2,6 MB; PowerToys programma principale 5,1 MB, Awake 15,7 MB, Always On Top 18,6 MB, Color Picker 100,9 MB, Quick Access 113,2 MB" src="compare-memory.webp" width="100%">

Con le stesse tre utilità attive, ToysRust usa **2,6 MB di memoria privata** e PowerToys 253,5 MB, in cinque processi. Con 15 utilità attive, ToysRust usa 3,6 MB. Sul processore non c’è una vera differenza: a riposo sono entrambi praticamente a zero.

<img alt="Dimensioni su disco: ToysRust 9 MB, PowerToys 1.062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>Tutte le misure e come sono state prese</b></summary>

PC: AMD Ryzen 5 7600X, 32 GB di memoria, Windows 11 Pro. Gennaio 2027.

| Processo | Memoria privata | Thread |
|---|---:|---:|
| **ToysRust 0.8.2**, quelle tre utilità | **2,6 MB** | **1** |
| PowerToys 0.103, programma principale | 5,1 MB | 11 |
| PowerToys.AlwaysOnTop | 18,6 MB | 6 |
| PowerToys.Awake | 15,7 MB | 17 |
| PowerToys.ColorPickerUI | 100,9 MB | 50 |
| PowerToys.QuickAccess | 113,2 MB | 53 |
| ToysRust 0.3.1, 15 utilità attive | 3,6 MB | 5 |

- Entrambi solo con Always On Top, Awake e Color Picker attivi, uno dopo l’altro sullo stesso PC, un minuto dopo l’avvio. I cinque processi di PowerToys occupano in tutto 253,5 MB.
- Un minuto dopo aver aperto e chiuso Color Picker: 2,8 MB per ToysRust, 281,6 MB per PowerToys.
- ToysRust 0.3.1: la copia installata, in uso quotidiano, 60 s a riposo: 0 ms di processore. Il suo working set, che conta la memoria condivisa con altri programmi, era di 28,9 MB. Con le impostazioni aperte, quella finestra occupava altri 56,3 MB fino alla chiusura.
- Disco: la cartella di PowerToys su quel PC aveva 2.929 file.

</details>

## ToysRust e PowerToys a confronto

|  | ToysRust | PowerToys |
|---|---|---|
| Memoria a riposo | **2,6 MB** | 254 MB |
| Processi in background | **1** | Diversi, secondo cosa è attivo |
| Dimensioni su disco | **9 MB** | 1.062 MB |
| File di impostazioni | Gli stessi | Gli stessi |
| Finestre di vetro e acrilico | **Sì, regolabili** | No |
| Telemetria | **Nessuna** | Facoltativa |
| Nuove utilità proprie | **7** | — |

## Cosa fa

Ogni utilità ha la sua sezione nella [guida](../utilities.md) (in inglese): scorciatoia, opzioni e differenze da PowerToys.

**Solo in ToysRust** — sette utilità che PowerToys non ha: azioni negli angoli dello schermo, una scorciatoia che disattiva tutti i microfoni, un’altra che cambia altoparlanti, un bordo attorno alla finestra che stai usando, le tue scorciatoie a caratteri grandi, una scorciatoia che riapre la finestra che hai chiuso e un ripiano per ciò che stai trascinando.

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Finestre** — agganciale a zone, tienine una in primo piano, ritagliale o apri un’intera scrivania in un colpo.

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**Strumenti** — trova e avvia qualsiasi cosa, preleva un colore, copia il testo dallo schermo, misura, ingrandisci e registra.

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**Tastiera e mouse** — rimappa i tasti, scrivi gli accenti, trova il puntatore o controlla più PC con un solo mouse.

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**File** — anteprima con un tasto, rinomina o ridimensiona in blocco e scopri chi tiene aperto un file.

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Sistema** — editor per ciò che Windows nasconde.

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: i layout e l’editor delle zone" src="zones.webp" width="100%"><br><sub>FancyZones: i layout e l’editor delle zone</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: cronologia, regolazioni e formati" src="colors.webp" width="100%"><br><sub>Color Picker: cronologia, regolazioni e formati</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename e Peek" src="files.webp" width="100%"><br><sub>PowerRename e Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces e Power Display" src="displays.webp" width="100%"><br><sub>Workspaces e Power Display</sub></td>
  </tr>
</table>

## Installazione

1. Scarica `toysrust-…-x64.exe` (`-arm64` per un PC con processore ARM) dall’[ultima versione](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Chiudi PowerToys dalla sua icona nell’area di notifica, se lo hai. I due non funzionano insieme.
3. Apri il file. Per tenerlo, scegli **Install on this computer** in Settings › Updates (l’interfaccia parte in inglese).

<details>
<summary><b>Se arrivi da PowerToys</b></summary>

- Le tue impostazioni ci sono fin dall’inizio: ToysRust usa la stessa cartella, `%LOCALAPPDATA%\Microsoft\PowerToys`. Cambia solo ciò che cambi tu e conserva ciò che non conosce.
- Puoi disinstallare PowerToys: quella cartella resta. Se ne vanno solo le impostazioni di Command Palette. Per conservarle, copia prima il contenuto di `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` in `%LOCALAPPDATA%\Microsoft.CmdPal`.
- Puoi anche tornare a PowerToys quando vuoi, con le impostazioni così come sono.

</details>

<details>
<summary><b>Aggiornamenti, installazione silenziosa e disinstallazione</b></summary>

- Si installa solo per il tuo utente, senza diritti di amministratore, in `%LOCALAPPDATA%\Programs\ToysRust`, con un collegamento nel menu Start.
- La copia installata cerca una nuova versione una volta al giorno e all’apertura delle impostazioni e chiede prima di installarla.
- Per portarlo su una chiavetta USB, non installarlo: attiva la **modalità portatile** in Settings › Backup and restore, e le impostazioni vanno in una cartella accanto al programma.
- Da terminale: `toysrust.exe --install`, oppure `toysrust.exe --install --quiet` senza domande.
- Per rimuoverlo: «App installate» di Windows o `toysrust.exe --uninstall`. Le impostazioni restano.
- Serve Windows 11 a 64 bit. Non è stato provato su Windows 10.

</details>

## Primi passi

ToysRust sta nell’area di notifica. Un clic sull’icona apre l’accesso rapido, con le tue utilità e i loro interruttori; le impostazioni sono a un altro clic. La guida di benvenuto spiega ogni utilità. La prima volta Bricky, il mattoncino del logo, ti fa da guida.

La lingua, all’inizio inglese, si cambia in Settings, come il materiale delle finestre (Mica, acrilico o vetro), il colore principale e le animazioni.

## Stato

Le 44 utilità ci sono, con oltre 400 test automatici, alcuni contro risposte registrate da PowerToys stesso. Come funziona ciascuna, in dettaglio, è nella [guida](../utilities.md).

Un problema o un’idea? [Scrivici](https://github.com/iagoesteevezz/toysRust/issues/new/choose). Per compilarlo, vedi il [README in inglese](../../README.md#build-from-source).

## Grazie

Al team e alla comunità di [PowerToys](https://github.com/microsoft/PowerToys), del cui lavoro questo è un porting, e a [rustyfiles](https://github.com/gelenmedya/rustyfiles), che ha ispirato le nostre impostazioni e questo README.

## Parlare di ToysRust

Articoli, video e post sono benvenuti, senza chiedere il permesso. Puoi usare il nome, il logo e le immagini di questa pagina. Per favore:

- cita **Iago Estévez** come sviluppatore,
- inserisci un link al [sito ufficiale](https://toysrust.iagoestevez.com/) o a [questo repository](https://github.com/iagoesteevezz/toysRust),
- indirizza le persone ai [download ufficiali](https://github.com/iagoesteevezz/toysRust/releases/latest), non a copie su altri siti.

## Licenza

[MIT](../../LICENSE). Alcune parti derivano da PowerToys, © Microsoft Corporation, anch’esso MIT: vedi [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md). ToysRust è un progetto indipendente, non affiliato a Microsoft.
