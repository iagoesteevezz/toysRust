<p align="center">
  <a href="../../README.md">English</a> ·
  <b>Español</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: Las utilidades de PowerToys, reescritas en Rust para gastar una mínima parte de la memoria." src="cover.webp" width="100%">

<p align="center">
  <b>Las utilidades de PowerToys, reescritas en Rust para gastar una mínima parte de la memoria.</b><br>
  44 utilidades, los mismos archivos de configuración y los mismos atajos, en un solo proceso pequeño.<br>
  Cierra PowerToys, abre ToysRust y sigue donde estabas.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3,6 MB</h3>de memoria con 15 utilidades activas<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>proceso en segundo plano<br><sub>PowerToys: 4 al medirlo</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>en disco<br><sub>PowerToys: 1062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>utilidades<br><sub>en 17 idiomas</sub></td>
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
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Descargar para Windows" src="https://img.shields.io/badge/Descargar_para_Windows-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=es"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>ToysRust es gratis. Si te resulta útil, puedes apoyar su desarrollo.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="Un paseo por los ajustes" src="tour.webp" width="100%"></a><br><sub>Un paseo por los ajustes</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="Command Palette mientras escribes" src="launcher.webp" width="100%"></a><br><sub>Command Palette mientras escribes</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="La guía de bienvenida" src="welcome.webp" width="100%"></a><br><sub>La guía de bienvenida</sub></td>
  </tr>
</table>

> [!WARNING]
> **Puede que Windows te avise al abrirlo.** SmartScreen puede mostrar «Windows protegió su PC» con los programas nuevos. Elige **Más información › Ejecutar de todas formas** si lo has descargado desde esta página.

> [!IMPORTANT]
> **Descarga ToysRust solo desde las [Releases](https://github.com/iagoesteevezz/toysRust/releases) de este repositorio.** GitHub muestra el SHA-256 junto a cada archivo. Cada versión pasa por VirusTotal: los informes están al final de sus notas. La copia instalada también se actualiza desde ahí.

<table>
  <tr>
    <td width="33%" valign="top"><b>Ligero</b><br>Una utilidad desactivada no existe: ni memoria, ni hooks, ni ventanas. Cada ventana devuelve todo lo que usaba al cerrarla.</td>
    <td width="33%" valign="top"><b>Sustituto directo</b><br>Lee y escribe la misma configuración que PowerToys. Tus zonas, atajos y teclas reasignadas están ahí desde el primer minuto, y siguen ahí si vuelves.</td>
    <td width="33%" valign="top"><b>Gratis y privado</b><br>Sin cuenta, sin anuncios y sin telemetría. La copia instalada pregunta a GitHub una vez al día y al abrir la configuración si hay versión nueva. Licencia MIT.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="La ventana de ajustes. Sigue el tema claro u oscuro de Windows." src="home-light.webp" width="100%">
</picture>

<sub>La ventana de ajustes. Sigue el tema claro u oscuro de Windows.</sub>

## Cuánto gasta

<img alt="Memoria en reposo con las mismas tres utilidades: ToysRust 2,6 MB; PowerToys programa principal 5,1 MB, Awake 15,7 MB, Always On Top 18,6 MB, Color Picker 100,9 MB, Quick Access 113,2 MB" src="compare-memory.webp" width="100%">

Con las mismas tres utilidades activas, ToysRust usa **2,6 MB de memoria privada** y PowerToys 253,5 MB, en cinco procesos. Con 15 utilidades activas, ToysRust usa 3,6 MB. En procesador no hay diferencia real: los dos están prácticamente a cero en reposo.

<img alt="Tamaño en disco: ToysRust 9 MB, PowerToys 1062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>Todas las medidas y cómo se tomaron</b></summary>

PC: AMD Ryzen 5 7600X, 32 GB de memoria, Windows 11 Pro. Enero de 2027.

| Proceso | Memoria privada | Hilos |
|---|---:|---:|
| **ToysRust 0.8.2**, esas tres utilidades | **2,6 MB** | **1** |
| PowerToys 0.103, programa principal | 5,1 MB | 11 |
| PowerToys.AlwaysOnTop | 18,6 MB | 6 |
| PowerToys.Awake | 15,7 MB | 17 |
| PowerToys.ColorPickerUI | 100,9 MB | 50 |
| PowerToys.QuickAccess | 113,2 MB | 53 |
| ToysRust 0.3.1, 15 utilidades activas | 3,6 MB | 5 |

- Los dos solo con Always On Top, Awake y Color Picker activados, uno después del otro en el mismo PC, un minuto después de arrancar. Los cinco procesos de PowerToys ocupan 253,5 MB en total.
- Un minuto después de abrir Color Picker una vez y cerrarlo: 2,8 MB en ToysRust y 281,6 MB en PowerToys.
- ToysRust 0.3.1: la copia instalada, en uso diario, 60 s en reposo: 0 ms de procesador. Su espacio de trabajo, que cuenta memoria compartida con otros programas, era de 28,9 MB. Con los ajustes abiertos, esa ventana ocupaba otros 56,3 MB hasta cerrarla.
- Disco: la carpeta de PowerToys en ese PC tenía 2929 archivos.

</details>

## ToysRust y PowerToys, cara a cara

|  | ToysRust | PowerToys |
|---|---|---|
| Memoria en reposo | **2,6 MB** | 254 MB |
| Procesos en segundo plano | **1** | Varios, según lo que esté activo |
| Tamaño en disco | **9 MB** | 1062 MB |
| Archivos de configuración | Los mismos | Los mismos |
| Ventanas de cristal y acrílico | **Sí, ajustables** | No |
| Telemetría | **Ninguna** | Opcional |
| Utilidades nuevas propias | **7** | — |

## Qué hace

Cada utilidad tiene su apartado en [la guía](../utilities.md) (en inglés): atajo, opciones y diferencias con PowerToys.

**Solo en ToysRust** — siete utilidades que PowerToys no tiene: acciones en las esquinas de la pantalla, un atajo que silencia todos los micrófonos, otro que cambia de altavoces, un borde en la ventana que usas, tus atajos en letras grandes, un atajo que recupera la ventana que cerraste y una bandeja para lo que estás arrastrando.

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Ventanas** — encájalas en zonas, deja una siempre encima, recórtalas o abre un escritorio entero de golpe.

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**Herramientas** — busca y abre lo que sea, captura un color, copia texto de la pantalla, mide, amplía y graba.

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**Teclado y ratón** — reasigna teclas, escribe acentos, encuentra el puntero o maneja varios PC con un solo ratón.

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**Archivos** — vista previa con una tecla, cambia nombres o tamaños en bloque y mira quién tiene abierto un archivo.

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Sistema** — editores para lo que Windows esconde.

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: los diseños y el editor de zonas" src="zones.webp" width="100%"><br><sub>FancyZones: los diseños y el editor de zonas</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: historial, ajustes y formatos" src="colors.webp" width="100%"><br><sub>Color Picker: historial, ajustes y formatos</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename y Peek" src="files.webp" width="100%"><br><sub>PowerRename y Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces y Power Display" src="displays.webp" width="100%"><br><sub>Workspaces y Power Display</sub></td>
  </tr>
</table>

## Instalar

1. Descarga `toysrust-…-x64.exe` (`-arm64` si tu PC tiene un procesador ARM) de la [última versión](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Cierra PowerToys desde su icono de la bandeja, si lo tienes. No funcionan los dos a la vez.
3. Abre el archivo. Para dejarlo instalado, elige **Install on this computer** en Settings › Updates (la interfaz empieza en inglés).

<details>
<summary><b>Si vienes de PowerToys</b></summary>

- Tus ajustes están ahí desde el principio: ToysRust usa la misma carpeta, `%LOCALAPPDATA%\Microsoft\PowerToys`. Solo cambia lo que tú cambias y conserva lo que no conoce.
- Puedes desinstalar PowerToys: esa carpeta se queda. Solo se van los ajustes de Command Palette. Para conservarlos, copia antes lo que hay en `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` a `%LOCALAPPDATA%\Microsoft.CmdPal`.
- También puedes volver a PowerToys cuando quieras, con tus ajustes tal como estén.

</details>

<details>
<summary><b>Actualizaciones, instalación sin preguntas y desinstalar</b></summary>

- Se instala solo para tu usuario, sin ser administrador, en `%LOCALAPPDATA%\Programs\ToysRust`, con acceso directo en el menú Inicio.
- La copia instalada busca una versión nueva una vez al día y al abrir la configuración y pregunta antes de instalarla.
- Para llevarlo en un USB, no lo instales: activa el **modo portátil** en Settings › Backup and restore, y los ajustes van en una carpeta junto al programa.
- Desde un terminal: `toysrust.exe --install`, o `toysrust.exe --install --quiet` sin preguntas.
- Se quita desde «Aplicaciones instaladas» de Windows o con `toysrust.exe --uninstall`. Tus ajustes se conservan.
- Necesita Windows 11 de 64 bits. No se ha probado en Windows 10.

</details>

## Primeros pasos

ToysRust vive en el área de notificación. Un clic en su icono abre el acceso rápido, con tus utilidades y sus interruptores; los ajustes están a un clic más. La guía de bienvenida explica cada utilidad. La primera vez, Bricky, el ladrillo del logo, te lo enseña todo.

El idioma, al principio inglés, se cambia en Settings. Ahí están también el material de las ventanas (Mica, acrílico o cristal), el color de énfasis y las animaciones.

## Estado

Las 44 utilidades están, con más de 400 pruebas automáticas, algunas contra respuestas grabadas del propio PowerToys. Cómo funciona cada una, en detalle, está en [la guía](../utilities.md).

¿Has encontrado un fallo o echas algo en falta? [Cuéntalo](https://github.com/iagoesteevezz/toysRust/issues/new/choose). Para compilarlo tú, mira el [README en inglés](../../README.md#build-from-source).

## Gracias

Al equipo y la comunidad de [PowerToys](https://github.com/microsoft/PowerToys), de cuyo trabajo esto es un porte, y a [rustyfiles](https://github.com/gelenmedya/rustyfiles), que inspiró nuestros ajustes y este README.

## Escribir sobre ToysRust

Los artículos, vídeos y publicaciones son bienvenidos, sin pedir permiso. Puedes usar el nombre, el logo y las imágenes de esta página. Por favor:

- nombra a **Iago Estévez** como desarrollador,
- enlaza la [web oficial](https://toysrust.iagoestevez.com/) o [este repositorio](https://github.com/iagoesteevezz/toysRust),
- envía a la gente a las [descargas oficiales](https://github.com/iagoesteevezz/toysRust/releases/latest), no a copias en otros sitios.

## Licencia

[MIT](../../LICENSE). Hay partes portadas de PowerToys, © Microsoft Corporation, también MIT: ver [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md). ToysRust es un proyecto independiente, sin relación con Microsoft.
