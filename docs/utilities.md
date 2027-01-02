# ToysRust utilities

Besides the utilities of PowerToys, ToysRust has five of its own: [Hot Corners](#hot-corners), [Mute Microphone](#mute-microphone), [Audio Switch](#audio-switch), [Active Window](#active-window) and [Keys On Screen](#keys-on-screen).

One section per utility: what it does, its default shortcut, and its main options. Every option is on the utility's page in ToysRust's Settings, where the shortcuts can be changed.

ToysRust reads and writes the same settings as PowerToys (`%LOCALAPPDATA%\Microsoft\PowerToys`), and does not start while PowerToys is running.

- [Report a bug](https://github.com/iagoesteevezz/toysRust/issues/new/choose)
- [Issues and feedback](https://github.com/iagoesteevezz/toysRust/issues)
- [Releases](https://github.com/iagoesteevezz/toysRust/releases)

## Settings

Under **Settings**, at the top of the window, are the pages about ToysRust itself:

- **Startup and language**: language, starting with Windows, running as administrator, and the page the window opens on.
- **Appearance**: theme, black background for OLED screens, accent color (also one of your own), text size, compact view and animations.
- **Transparency**: the material of the windows and flyouts, with ready-made looks.
- **Quick Access and icon**: what each click on the tray icon does, whether the icon is shown, and the columns and icons of Quick Access.
- **Shortcuts**: every shortcut in one list, with a search, conflicts and the default one click away. Shortcuts can be left to full-screen programs, or to the programs you choose.
- **Notifications**: their sound, whether they show over a full-screen program, and how long signs stay.
- **Updates**: installing ToysRust, how often it looks for a new version, and skipping one.
- **Backup and restore**: copies by hand or automatic, restoring any of them, exporting and importing everything in one file, and starting again. **Portable mode**, for a copy that is not installed, keeps the settings, their copies, the log and the updates in `ToysRust-data`, a folder beside the program. ZoomIt's options are in the registry, as in PowerToys, and stay on each computer.
- **Changed settings**: what you have set differently from the defaults, to go to it or put it back.
- **Performance**: the processor and memory ToysRust is using.
- **Privacy**: what uses the network, which histories are kept, with a button to clear each one, and which utilities follow the keys or the mouse.
- **Diagnostics**: checks with their repair, the last errors, and a report to paste in an issue.
- **About and help**: version, links, the tour and the licences.

## Running as administrator

Windows does not let a normal program act on windows that run as administrator: shortcuts may not reach them and their windows cannot be moved, pinned or snapped. In Settings > Startup and language, "Restart as administrator" starts ToysRust with those rights. "Always run as administrator" does it at every start, and Windows asks for permission each time.

## Always On Top

Keeps the active window above the others, with a colored border.

- Shortcut: `Win+Ctrl+T`. Opacity up and down: `Win+Ctrl+=` and `Win+Ctrl+-`.
- Options: border color, thickness and opacity, rounded corners, sound, excluded apps.

## Reopen Window

Brings back the window closed last: a File Explorer window in the same folder, a program started again.

- Shortcuts: Win + Ctrl + Shift + Z reopens it (press again for the one before); Win + Ctrl + Shift + H shows the list.
- Options: whether the first shortcut reopens the window at once or shows the list, how many windows are remembered, File Explorer windows, programs, put back in its place, excluded programs.
- A program gets again only the documents and folders among its arguments that still exist; other options are not repeated, and browsers, consoles, installers and script hosts are treated apart. The folder it had started in cannot be known.
- A window whose program only hides it and goes on next to the clock counts too. The list is kept in memory only.
- Of a browser only its name is listed, not the page.

## Active Window

Puts a border around the window you are using and, if you like, darkens everything else.

- Shortcut: `Win+Ctrl+Shift+F` turns it on and off until ToysRust starts again.
- Options: the border, its thickness and color, how dark the rest of the screen gets, and excluded apps.
- A maximized window has no border, and one that fills the screen darkens nothing. A dialog does not darken the window it belongs to.

## Awake

Keeps the computer awake without changing the power plan.

- Click its icon next to the clock, blue while it is on and gray while it is off. The Awake submenu of ToysRust's own icon and `toysrust.exe --awake` do the same.
- Options: keep awake indefinitely, for a time or until a date, keep the screen on, and hide the icon.
- Shortcuts, without keys until you choose them: turn it on and off, and keep awake for 30 minutes, 1 hour or 2 hours. Pressing one again counts from that moment.

## Color Picker

Picks the color under the pointer and copies it in the format you choose.

- Shortcut: `Win+Shift+C`.
- Options: what the shortcut opens, copied format, custom formats, color name.

## Drop Shelf

A small shelf that holds what you drag while you look for where it goes. Only in ToysRust.

- Shake the mouse while dragging, or press `Win+Shift+B`. Drop files, folders, text, links or pictures on it, and drag them out one by one or all at once.
- Double click opens an item. The shelf stays over the other windows and never takes the focus.
- Your files are never moved, changed or deleted: dragging from the shelf copies or links them. Text, links and pictures that are not files are kept as `.txt`, `.url` and `.png` files of its own, which it deletes.
- What is on the shelf is kept until ToysRust closes.
- Options: shortcut, shaking and its sensitivity, keep items after dragging them out, close when empty, excluded apps.
- Windows does not allow dragging between it and programs run as administrator.

## FancyZones

Snaps windows into zones of a layout.

- Shortcut: hold `Shift` while dragging a window. Editor: `Win+Shift+` the key below `Esc`.
- Options: zone appearance, window switching within a zone, moving with `Win` and arrows, sending the window to a zone by its number (`Win+Alt+1`…, off at first), excluded apps.
- The zone of each browser profile and web app is remembered on its own.

## Mouse utilities

Seven helpers for the mouse, on one page of Settings.

### Find My Mouse

Dims the screen around the pointer. Press `Ctrl` twice, or choose shaking the mouse or a shortcut.

### Mouse Highlighter

Shows a circle on each click. Shortcut: `Win+Shift+H`.

### Mouse Pointer Crosshairs

Lines through the pointer, and a gliding cursor driven by the keyboard. Shortcuts: `Win+Alt+P` and `Win+Alt+.`. Unlike PowerToys, the gliding cursor also reaches monitors left of or above the main one.

### Cursor Wrap

Moves the pointer to the opposite side when it leaves the screen. Shortcut: `Win+Alt+U`.

### Mouse Button Lock

Holds a mouse button for you, to drag without keeping it pressed.

### Auto Hide Cursor

Hides the pointer while you type or after a rest.

### Mouse Jump

Shows a small picture of all screens: click to move the pointer there. Shortcut: `Win+Shift+D`.

## Window Hopper

Switches between the windows of the same application (Alt Window Cycle).

- Shortcut: `Alt+` the key below `Esc` (with `Shift`, backwards).
- Options: the two shortcuts.

## Workspaces

Saves a set of applications with their window positions and opens them again.

- Shortcut: `Win+Ctrl+` the key below `Esc`, for the editor.
- Options: capture, edit and launch workspaces, create desktop shortcuts.
- Each application can open on its own virtual desktop: tick "Windows of every virtual desktop" when capturing, or choose it among the application's options. On launching, ToysRust shows each desktop in its turn, making those missing, and comes back to the one you were on.

## Grab And Move

Moves a window by dragging anywhere in it with `Alt` held; the right button resizes it. On a touch screen or touchpad, also with the key held, one finger moves it and two can resize it.

- Options: modifier key, excluded apps, off in games.

## Hot Corners

Rest the pointer in a corner of the screen and something happens: Task View, the desktop, the Start menu, the notifications, the quick settings, the lock screen, the screen turned off or Command Palette.

- Options: what each corner does (nothing, until you choose), the delay, and whether it also works while an app fills the screen.
- With several screens, only the corners where the desktop ends count, so moving from one screen to another triggers nothing. Nothing happens either while a button of the mouse is held.

## Mute Microphone

Turns off every microphone of the computer with one shortcut, whatever app is using it, and turns them on again the same way.

- Shortcut: `Win+Shift+A`.
- Options: the sign on the screen (while it is muted, only for a moment, or never) and its position.
- A microphone connected while they are off is muted too. If you turn one on somewhere else, the sign goes away. Closing ToysRust turns them on again.

## Audio Switch

Sends the sound to the next device with a shortcut: from the speakers to the headphones and back, without opening Windows' settings. Another one does the same with the microphones.

- Shortcuts: `Ctrl+Alt+F11` for playback and `Ctrl+Alt+F7` for the microphone.
- Keep `Ctrl+Alt` down and press the other key again to go on to the next one.
- Options: which devices take part, whether calls change too, and the sign with the name of the new device.
- A device plugged in later takes part from the start; untick it in Settings if you do not want it.

## Mouse Without Borders

Uses one mouse and keyboard on several of your computers, and shares clipboard and files.

- Shortcuts: `Win+Ctrl+Alt+E` toggles Easy Mouse, `Win+Ctrl+Alt+L` locks the machines, `Win+Ctrl+Alt+R` reconnects.
- Options: security key, machine layout, Easy Mouse, clipboard and file transfer.

## Light Switch

Changes Windows between light and dark by time, by sunrise and sunset, following Night light, or by whether an external monitor is connected.

- Shortcut: `Win+Ctrl+Shift+D`.
- Options: schedule, what changes (taskbar and Start, apps, accent color), waiting while something is in full screen or a chosen app is in front, Power Display profiles.
- With an external monitor: light (or dark, as chosen) while one is connected, even with the lid closed, and the other theme with only the built-in screen. A theme chosen by hand stays until the next connect or disconnect. A desktop computer always counts as connected; in a remote desktop session nothing changes.
- Power Display profiles need Power Display on and a profile created there.

## Text Extractor

Copies the text of a part of the screen.

- Shortcut: `Win+Shift+T`.
- Options: language, default mode (normal, single line, table).

### Supported languages

Text is read by Windows' own OCR, so only the installed OCR language packs work. To see them, run PowerShell as administrator:

```powershell
Get-WindowsCapability -Online | Where-Object { $_.Name -like 'Language.OCR*' }
```

To add one, for example Spanish:

```powershell
Get-WindowsCapability -Online | Where-Object { $_.Name -like 'Language.OCR*es-ES*' } | Add-WindowsCapability -Online
```

Restart ToysRust afterwards.

## ZoomIt

Zoom and drawing for presentations, break timer and screen recording.

- Shortcuts: `Ctrl+1` zoom, `Ctrl+2` draw, `Ctrl+3` break timer, `Ctrl+4` live zoom, `Ctrl+5` record, `Ctrl+6` snip.
- Options: all of ZoomIt's, stored where ZoomIt keeps them.

## Crop And Lock

Shows a cropped part of a window in a small window of its own.

- Shortcuts: `Win+Ctrl+Shift+T` thumbnail, `Win+Ctrl+Shift+R` reparent, `Win+Ctrl+Shift+S` screenshot.
- Options: the shortcuts.

## Advanced Paste

Pastes the clipboard as plain text, Markdown, JSON or a file.

- Shortcuts: `Win+Shift+V` opens the window, `Win+Ctrl+Alt+V` pastes as plain text.
- The window does not take the focus: menus and dialogs of your program stay open while you choose with the arrows and `Enter`, or `Ctrl+1` to `Ctrl+9`. Any other key goes to your program. Above its number, each action shows its own shortcut, which works without the window. With Paste with AI on, it does take the focus while there is text, to type in its box.
- The clock beside the preview opens the clipboard history, pictures included: choose an entry to work with it, or delete it. Windows keeps that history; `Win+V` turns it on.
- Windows forgets its history when the computer restarts. "Keep the clipboard history after a restart" (off until you turn it on) makes ToysRust keep the texts you copy, the last 200 of 30 days, in an encrypted file that only your Windows user can read. What programs mark as private, such as passwords, is not kept.
- Options: shortcuts for each format, closing on losing focus.
- Paste with AI (off until you turn it on): write what to do with the copied text ("translate to English") in the box over the actions and see the answer before pasting it. It works with Ollama or LM Studio on this computer, or with Google Gemini, OpenAI, OpenRouter or any compatible service with your own key, which Windows keeps in its Credential Manager. "Choose from the list" shows the models the service has.
- Custom actions: what you ask the AI often, saved with a name and a shortcut of its own. Press it and the copied text is changed and pasted; if you have gone to another window meanwhile, the answer is shown instead. They are read from and saved where PowerToys keeps them.

## Keyboard Manager

Remaps keys and shortcuts.

- Shortcut: `Win+Shift+Q` opens the editor.
- Options: key and shortcut remappings, for all programs or one.

## Keys On Screen

Writes the shortcuts you press in large letters, for a presentation, a class or a recording.

- Shortcut: `Win+Shift+K` starts and stops it. Until then no key is looked at.
- Options: the size of the text, its position, how long it stays, and starting with it on.
- What you type is not shown, only shortcuts and keys such as Enter or F5. There is an option to show the letters too: then passwords are seen as well.

## Quick Accent

Types accented characters: hold a letter and press `Space` or an arrow.

- Options: languages, activation key, toolbar position, delays.

## Screen Ruler

Measures pixels on the screen.

- Shortcut: `Win+Ctrl+Shift+M`.
- Options: line color, edge detection tolerance, units.

## Shortcut Guide

Shows the keyboard shortcuts of Windows and of the active application.

- Shortcut: `Win+Shift+/`.
- Options: theme, side of the screen, excluded apps.
- Drag it by its title to put it anywhere: it opens there the next time. Choosing the other side in Settings brings it back.
- The **ToysRust** tab has the shortcuts of the utilities you have on, as you have set them.
- The numbers over the taskbar belong to `Win+1` to `Win+0`, which open the button with that number. They show beside the guide while its taskbar shortcuts are in view, and by themselves when `Win` is held.
- The shortcuts of Windows are in your language, and can be searched in it or in English.
- Scroll with the wheel, a touchpad, the bar or the keys, and type to search. Rest the pointer on a program to read its whole name.
- The shortcuts of Windows and of more than 40 programs come inside ToysRust. Others can be added in `%LOCALAPPDATA%\Microsoft\WinGet\KeyboardShortcuts`.

## Command Palette

A launcher for applications, commands, calculations, bookmarks, windows and extensions.

- Shortcut: `Win+Alt+Space`.
- Options: the shortcut, theme and material, position, providers with their options and aliases, dock.
- Drag it by any empty part of its top or bottom, and resize it by its edges. It remembers its size, and also its place if "Show on" is "Last position".
- The dock also shows the bands of extensions, up to date. Pin them from the "More" menu of any command of the extension. A right click on one shows its own commands. What opens a page opens it right there, beside the dock, and a second click closes it. The right click also hides the title or the subtitle of each thing and unpins it; the compact size, theme, material and background (a color or a picture) are in the settings, as well as hiding it until the pointer touches its edge. `Win+Alt+J` takes the keyboard to the dock and then goes from item to item; `Enter` opens one and `Escape` leaves. With several screens, each can have its dock, with its own edge and its own items.
- `Alt+1` to `Alt+9` open one of the results in view; their numbers are shown while `Alt` is held.
- **Files** searches by name in Windows' index, or with [Everything](https://www.voidtools.com) while it is open, and walks folders when a path is typed.
- **Calculator** keeps the last hundred results, to copy or edit them again.
- **Clipboard history** also shows the pictures. Entries are pasted with their format, or as plain text from the "More" menu, and can be deleted with `Ctrl+Delete`.
- Typing on the home page also finds pages of Windows' settings, the time and date, and Remote Desktop servers.

## PowerToys Run

A quick launcher.

- Shortcut: `Alt+Space`.
- Options: theme, position, number of results, and each plugin's keyword and settings.

### Direct activation commands

Start a query with a plugin's keyword to ask only that plugin. The keywords can be changed on the Settings page.

| Keyword | Plugin |
|---|---|
| `=` | Calculator |
| `?` | Windows Search (files and folders), or [Everything](https://www.voidtools.com) while it is open |
| `.` | Programs |
| `<` | Window walker |
| `??` | Web search |
| `//` | Web addresses |
| `>` | Shell commands |
| `$` | Windows Settings |
| `)` | Time and date |
| `%%` | Unit converter |
| `#` | Value generator |
| `:` | Registry |
| `!` | Services |
| `!!` | History |
| `@` | ToysRust utilities |
| `_` | Windows Terminal |
| `{` | VS Code workspaces |
| `o:` | OneNote |

### Programs

- The letters that match what you typed are shown in bold.
- Besides the Start menu, it finds the programs and shortcuts on the desktop, and any command of your `PATH` by its exact name, such as `regedit`. An option of the Program plugin, and of Installed apps in Command Palette, lists them all, portable programs included.
- Arguments can be typed after the name: `code -- C:\work`, or directly when they start with `-` or `/`, as in `notepad /p notes.txt`.

### Plugins

ToysRust has PowerToys' twenty plugins built in.

The [plugins the community makes](https://github.com/microsoft/PowerToys/blob/main/doc/thirdPartyRunPlugins.md) work too, the same files made for PowerToys:

- On the Settings page, "Add from a .zip" takes the file its author publishes. Or put its folder yourself in `%LOCALAPPDATA%\Microsoft\PowerToys\PowerToys Run\Plugins`, the one PowerToys uses. "Open folder" goes there.
- That is all: the next time you open PowerToys Run it is there, with its keyword and its options on the Settings page. The ones you already had in PowerToys need nothing.
- They are written for .NET. If the PC does not have .NET 11, ToysRust downloads it from Microsoft with the first plugin, about 90 MB, to a folder of its own. Uninstalling ToysRust removes it.
- They run in a process apart, which only exists if you have one on. A plugin is a program: add those of authors you trust.

## Peek

Previews the file selected in Explorer.

- Shortcut: `Space`.
- On a folder or a disk it lists what is inside with its size, the largest first. With nothing selected it shows the folder you are in. Click a folder to go in, or a file to see it; `Backspace` goes back.
- Options: the shortcut, closing on losing focus, source code preview.
- HTML, Markdown, PDF and SVG are shown with the WebView2 runtime.

## Power Display

Controls brightness, contrast, volume and more of your monitors.

- Shortcut: `Win+Ctrl+Shift+P`.
- Each monitor can be hidden from its own card, and the eye at the bottom brings it back.
- Undo and redo every change (`Ctrl+Z`, `Ctrl+Y`).
- With more than one monitor on, "More options" on a card disconnects that monitor from Windows without touching its cable, and "Connect" brings it back, with the windows it had, except those you have moved since. The last one always stays on. If you ever end up without a picture, press `Win+P` and choose "Extend".
- Rest the pointer on an icon to read what it changes.
- Options: which controls each monitor shows, profiles, tray icon, shortcuts for more and less brightness (not set at first).

### Monitor safety note

Power Display reads each monitor's DDC/CI capabilities when it starts. A few monitors report malformed data that can trigger a Windows kernel bug and crash the system. If that happens, Power Display turns itself off at the next start; leave it off with that monitor connected.

## PowerRename

Renames many files at once, with search and replace or regular expressions.

- No shortcut: right-click the selected files in Explorer (in Windows 11, under "Show more options").
- `$PARENT_FOLDER_NAME` in the replacement is the name of the folder of each file.
- Options: menu position, autocomplete history.

## Image Resizer

Resizes images from Explorer.

- No shortcut: right-click the images (in Windows 11, under "Show more options").
- Options: sizes, quality, format, file name.

## File Explorer add-ons

Previews and thumbnails in Explorer for SVG, source code, Markdown, PDF, G-code, QOI and STL.

- No shortcut.
- Options: each preview and thumbnail on or off.
- File types that already have another handler are left alone.

## File Locksmith

Shows which processes are using a file or folder.

- No shortcut: right-click in Explorer (in Windows 11, under "Show more options").
- Options: normal or extended menu.

## New+

Creates files and folders from your own templates.

- No shortcut: right-click the background of a folder (in Windows 11, under "Show more options").
- Options: templates folder, hiding extensions and leading digits, variables.

### Templates location

Templates are the files and folders inside `%LOCALAPPDATA%\Microsoft\PowerToys\NewPlus\Templates`. Put there anything you want to create often. Another folder can be chosen on the New+ page.

### Variables

With variables on, names may contain `$YYYY`, `$MM`, `$DD`, `$hh`, `$mm`, `$ss`, `$PARENT_FOLDER_NAME` and environment variables such as `%USERNAME%`.

## Hosts File Editor

Edits the hosts file.

- No shortcut: open it from Settings or Quick access.
- Options: backups, position of extra lines, encoding.

## Environment Variables

Edits environment variables and groups them in profiles.

- No shortcut: open it from Settings or Quick access.
- Options: run as administrator.

## Registry Preview

Shows and edits `.reg` files.

- No shortcut: open it from Settings or Quick access.
- Options: none.

## Command Not Found

A PowerShell module that suggests the WinGet package of a command that is missing.

- No shortcut: install it from its Settings page.
- Options: install and uninstall.
