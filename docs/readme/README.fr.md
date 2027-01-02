<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <b>Français</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: Les utilitaires de PowerToys, réécrits en Rust pour n’utiliser qu’une fraction de la mémoire." src="cover.webp" width="100%">

<p align="center">
  <b>Les utilitaires de PowerToys, réécrits en Rust pour n’utiliser qu’une fraction de la mémoire.</b><br>
  44 utilitaires, les mêmes fichiers de paramètres et les mêmes raccourcis, dans un seul petit processus.<br>
  Fermez PowerToys, ouvrez ToysRust et reprenez là où vous en étiez.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3,6 Mo</h3>de mémoire avec 15 utilitaires actifs<br><sub>PowerToys : 254 Mo</sub></td>
    <td align="center" width="25%"><h3>1</h3>processus en arrière-plan<br><sub>PowerToys : 4 lors de la mesure</sub></td>
    <td align="center" width="25%"><h3>9 Mo</h3>sur le disque<br><sub>PowerToys : 1 062 Mo</sub></td>
    <td align="center" width="25%"><h3>44</h3>utilitaires<br><sub>en 17 langues</sub></td>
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
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Télécharger pour Windows" src="https://img.shields.io/badge/Télécharger_pour_Windows-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=fr"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust est gratuit. S’il vous est utile, vous pouvez soutenir son développement.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="Un tour des paramètres" src="tour.webp" width="100%"></a><br><sub>Un tour des paramètres</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="Command Palette pendant la saisie" src="launcher.webp" width="100%"></a><br><sub>Command Palette pendant la saisie</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="Le guide de bienvenue" src="welcome.webp" width="100%"></a><br><sub>Le guide de bienvenue</sub></td>
  </tr>
</table>

> [!WARNING]
> **Windows peut vous avertir à l’ouverture.** Avec les nouveaux programmes, SmartScreen peut afficher « Windows a protégé votre ordinateur ». Choisissez **Informations complémentaires › Exécuter quand même** si vous l’avez téléchargé depuis cette page.

> [!IMPORTANT]
> **Téléchargez ToysRust uniquement depuis les [Releases](https://github.com/iagoesteevezz/toysRust/releases) de ce dépôt.** GitHub affiche le SHA-256 à côté de chaque fichier. Chaque version est analysée sur VirusTotal : les rapports sont à la fin de ses notes. La copie installée se met aussi à jour depuis là.

<table>
  <tr>
    <td width="33%" valign="top"><b>Léger</b><br>Un utilitaire désactivé n’existe pas : ni mémoire, ni hooks, ni fenêtres. Chaque fenêtre rend tout ce qu’elle utilisait quand vous la fermez.</td>
    <td width="33%" valign="top"><b>Remplacement direct</b><br>Il lit et écrit les mêmes paramètres que PowerToys. Vos zones, raccourcis et touches remappées sont là dès la première minute, et y restent si vous revenez en arrière.</td>
    <td width="33%" valign="top"><b>Gratuit et privé</b><br>Ni compte, ni publicité, ni télémétrie. La copie installée demande une fois par jour et à l’ouverture des paramètres à GitHub s’il y a une nouvelle version. Licence MIT.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="La fenêtre des paramètres. Elle suit le thème clair ou sombre de Windows." src="home-light.webp" width="100%">
</picture>

<sub>La fenêtre des paramètres. Elle suit le thème clair ou sombre de Windows.</sub>

## Sa légèreté

<img alt="Mémoire au repos avec les trois mêmes utilitaires : ToysRust 2,6 Mo ; PowerToys programme principal 5,1 Mo, Awake 15,7 Mo, Always On Top 18,6 Mo, Color Picker 100,9 Mo, Quick Access 113,2 Mo" src="compare-memory.webp" width="100%">

Avec les trois mêmes utilitaires actifs, ToysRust utilise **2,6 Mo de mémoire privée** et PowerToys 253,5 Mo, en cinq processus. Avec 15 utilitaires actifs, ToysRust utilise 3,6 Mo. Côté processeur, pas de vraie différence : au repos, les deux sont pratiquement à zéro.

<img alt="Taille sur le disque : ToysRust 9 Mo, PowerToys 1 062 Mo" src="compare-disk.webp" width="100%">

<details>
<summary><b>Toutes les mesures et comment elles ont été prises</b></summary>

PC : AMD Ryzen 5 7600X, 32 Go de mémoire, Windows 11 Pro. Janvier 2027.

| Processus | Mémoire privée | Threads |
|---|---:|---:|
| **ToysRust 0.8.2**, ces trois utilitaires | **2,6 Mo** | **1** |
| PowerToys 0.103, programme principal | 5,1 Mo | 11 |
| PowerToys.AlwaysOnTop | 18,6 Mo | 6 |
| PowerToys.Awake | 15,7 Mo | 17 |
| PowerToys.ColorPickerUI | 100,9 Mo | 50 |
| PowerToys.QuickAccess | 113,2 Mo | 53 |
| ToysRust 0.3.1, 15 utilitaires actifs | 3,6 Mo | 5 |

- Les deux avec seulement Always On Top, Awake et Color Picker actifs, l’un après l’autre sur le même PC, une minute après le démarrage. Les cinq processus de PowerToys occupent 253,5 Mo au total.
- Une minute après avoir ouvert puis fermé Color Picker : 2,8 Mo pour ToysRust, 281,6 Mo pour PowerToys.
- ToysRust 0.3.1 : la copie installée, utilisée au quotidien, 60 s au repos : 0 ms de processeur. Sa plage de travail, qui compte la mémoire partagée avec d’autres programmes, était de 28,9 Mo. Paramètres ouverts, cette fenêtre occupait 56,3 Mo de plus jusqu’à sa fermeture.
- Disque : le dossier de PowerToys sur ce PC contenait 2 929 fichiers.

</details>

## ToysRust et PowerToys côte à côte

|  | ToysRust | PowerToys |
|---|---|---|
| Mémoire au repos | **2,6 Mo** | 254 Mo |
| Processus en arrière-plan | **1** | Plusieurs, selon ce qui est actif |
| Taille sur le disque | **9 Mo** | 1 062 Mo |
| Fichiers de paramètres | Les mêmes | Les mêmes |
| Fenêtres en verre et acrylique | **Oui, réglables** | Non |
| Télémétrie | **Aucune** | Facultative |
| Nouveaux utilitaires inédits | **7** | — |

## Ce qu’il fait

Chaque utilitaire a sa section dans [le guide](../utilities.md) (en anglais) : raccourci, options et différences avec PowerToys.

**Uniquement dans ToysRust** — sept utilitaires que PowerToys n’a pas : des actions dans les coins de l’écran, un raccourci qui coupe tous les micros, un autre qui change de haut-parleurs, une bordure autour de la fenêtre que vous utilisez, vos raccourcis en grandes lettres, un raccourci qui rouvre la fenêtre que vous avez fermée et une étagère pour ce que vous faites glisser.

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Fenêtres** — ancrez-les dans des zones, gardez-en une au premier plan, rognez-les ou ouvrez tout un bureau d’un coup.

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**Outils** — trouvez et lancez n’importe quoi, prélevez une couleur, copiez le texte à l’écran, mesurez, zoomez et enregistrez.

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**Clavier et souris** — remappez des touches, tapez des accents, retrouvez le pointeur ou pilotez plusieurs PC avec une seule souris.

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**Fichiers** — aperçu d’une touche, renommage et redimensionnement en masse, et qui garde un fichier ouvert.

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Système** — des éditeurs pour ce que Windows cache.

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones : les dispositions et l’éditeur de zones" src="zones.webp" width="100%"><br><sub>FancyZones : les dispositions et l’éditeur de zones</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker : historique, réglages et formats" src="colors.webp" width="100%"><br><sub>Color Picker : historique, réglages et formats</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename et Peek" src="files.webp" width="100%"><br><sub>PowerRename et Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces et Power Display" src="displays.webp" width="100%"><br><sub>Workspaces et Power Display</sub></td>
  </tr>
</table>

## Installer

1. Téléchargez `toysrust-…-x64.exe` (`-arm64` pour un PC à processeur ARM) depuis la [dernière version](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Fermez PowerToys depuis son icône de la zone de notification, si vous l’avez. Les deux ne fonctionnent pas ensemble.
3. Ouvrez le fichier. Pour le garder, choisissez **Install on this computer** dans Settings › Updates (l’interface démarre en anglais).

<details>
<summary><b>Si vous venez de PowerToys</b></summary>

- Vos paramètres sont là dès le départ : ToysRust utilise le même dossier, `%LOCALAPPDATA%\Microsoft\PowerToys`. Il ne change que ce que vous changez et conserve ce qu’il ne connaît pas.
- Vous pouvez désinstaller PowerToys : ce dossier reste. Seuls les paramètres de Command Palette partent avec lui. Pour les garder, copiez d’abord le contenu de `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` dans `%LOCALAPPDATA%\Microsoft.CmdPal`.
- Vous pouvez aussi revenir à PowerToys quand vous voulez, avec vos paramètres tels quels.

</details>

<details>
<summary><b>Mises à jour, installation silencieuse et désinstallation</b></summary>

- Il s’installe pour votre utilisateur seulement, sans droits d’administrateur, dans `%LOCALAPPDATA%\Programs\ToysRust`, avec un raccourci dans le menu Démarrer.
- La copie installée cherche une nouvelle version une fois par jour et à l’ouverture des paramètres et demande avant de l’installer.
- Pour l’emporter sur une clé USB, ne l’installez pas : activez le **mode portable** dans Settings › Backup and restore, et les réglages vont dans un dossier à côté du programme.
- Depuis un terminal : `toysrust.exe --install`, ou `toysrust.exe --install --quiet` sans questions.
- Pour le supprimer : « Applications installées » de Windows ou `toysrust.exe --uninstall`. Vos paramètres sont conservés.
- Il faut Windows 11 64 bits. Il n’a pas été testé sous Windows 10.

</details>

## Premiers pas

ToysRust se trouve dans la zone de notification. Un clic sur son icône ouvre l’accès rapide, avec vos utilitaires et leurs interrupteurs ; les paramètres sont à un clic de plus. Le guide de bienvenue explique chaque utilitaire. La première fois, Bricky, la brique du logo, vous fait visiter.

La langue, l’anglais au départ, se change dans Settings, comme le matériau des fenêtres (Mica, acrylique ou verre), la couleur d’accentuation et les animations.

## État

Les 44 utilitaires sont là, avec plus de 400 tests automatiques, certains par rapport à des réponses enregistrées de PowerToys lui-même. Le fonctionnement de chacun, en détail, est dans [le guide](../utilities.md).

Un problème, une idée ? [Dites-le-nous](https://github.com/iagoesteevezz/toysRust/issues/new/choose). Pour le compiler, voyez le [README en anglais](../../README.md#build-from-source).

## Merci

À l’équipe et à la communauté de [PowerToys](https://github.com/microsoft/PowerToys), dont ceci est un portage, et à [rustyfiles](https://github.com/gelenmedya/rustyfiles), qui a inspiré nos paramètres et ce README.

## Parler de ToysRust

Les articles, vidéos et publications sont les bienvenus, sans demander la permission. Vous pouvez utiliser le nom, le logo et les images de cette page. Merci de :

- citer **Iago Estévez** comme développeur,
- mettre un lien vers le [site officiel](https://toysrust.iagoestevez.com/) ou [ce dépôt](https://github.com/iagoesteevezz/toysRust),
- renvoyer vers les [téléchargements officiels](https://github.com/iagoesteevezz/toysRust/releases/latest), pas vers des copies sur d’autres sites.

## Licence

[MIT](../../LICENSE). Des parties sont portées de PowerToys, © Microsoft Corporation, également MIT : voir [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md). ToysRust est un projet indépendant, sans lien avec Microsoft.
