# Changes of ToysRust

The "What's new" window shows this file. Newest first, each release headed `## version - yyyy-mm-dd`;
`###` headings, `-` lists and `**bold**` are understood.

## 0.9.1 - unreleased

### New

- **Command Palette**: the right button opens the menu of a result, and a file or folder can be seen in Peek with `Ctrl+Space`, while Peek is on (#42, by pheotry).

### Fixed

- When you choose a shortcut, the keys you have changed in Keyboard Manager count as what they now are; before, a shortcut chosen with one of them never answered (#41, by Spaddassin).

## 0.9.0 - 2027-01-02

### New

- **Reopen Window**: `Win+Ctrl+Shift+Z` brings back the window you closed last, in its place: a folder, or a program started again. `Win+Ctrl+Shift+H` lists the last ones to choose from, and the first shortcut can show that list too. The list is only in memory. Off until you turn it on.
- **Drop Shelf**: shake the mouse while you drag, or press `Win+Shift+B`, and leave files, text, links or pictures on a small shelf to drag them out later. Your files are never moved or deleted. Off until you turn it on. Idea by DrM7md, of Samtix, like Reopen Window.
- The home page shows a button when there is a new version, which is now looked for when you open the settings too.
- **Command Palette** and **PowerToys Run**: choose what "Open in console" opens: Command Prompt, Windows PowerShell, PowerShell 7 or Windows Terminal (#40, by pheotry).

### Fixed

- Power Display's icon can be moved next to the clock without ToysRust's going with it (#39, by pheotry).

## 0.8.2 - 2027-01-02

### New

- **Advanced Paste** can keep the clipboard history after a restart: the texts you copy, encrypted, next to Windows' own. Off until you turn it on.
- **Peek** shows what fills a folder or a disk: everything in it, the largest first. Press `Space` on a folder, or with nothing selected to see the one you are in; click a folder to go in, `Backspace` to go back.
- **Command Palette** and **PowerToys Run** can also list the programs in the folders of your `PATH`, such as portable ones. Off until you turn it on: in Command Palette's settings, Extensions › Installed apps; in PowerToys Run's, the Program plugin (#32).
- **Command Palette's dock** opens its pages right under what you click, can be compact, and has its theme, material, labels and whether it stays on top in the settings. It can hide until the pointer touches its edge, have a color or a picture behind, and be on every screen, each with its own edge and its own items. `Win+Alt+J` takes the keyboard to it. Right-click anything on it to hide its texts or unpin it (#33).

### Fixes

- **Command Palette's dock** shows the whole text of an extension beside the bar when the pointer rests on it. Thanks to Fernando Pereira.
- **Advanced Paste's window** shows the shortcut of each action, which works anywhere, above its number in the list. A number you use as a shortcut is no longer offered there.
- **Crop And Lock** lets you move, minimize and close the cropped window of a browser, Discord and the like (#31).

## 0.8.1 - 2027-01-01

### New

- **Paste with AI** keeps what you ask often, each with a name and a shortcut of its own: copy, press it, and the result is pasted. They are also in the window of Advanced Paste, and those you have in PowerToys are there already.
- **Command Palette's dock** shows the bands of extensions, live, with their menus. Thanks to Fernando Pereira.
- **Command Palette** finds the extensions you install while it is running.
- **Paste with AI** has its box ready to type as soon as the window of Advanced Paste opens.
- **Advanced Paste** shows the clipboard history, with its pictures, to choose an entry or delete it.
- **Awake** has shortcuts to keep the computer awake for 30 minutes, 1 hour or 2 hours, and to turn it on and off. Choose the keys in its settings.
- **Czech.** ToysRust now speaks seventeen languages.

### Fixes

- **Command Palette's settings window** has the buttons to close, maximize and minimize it.
- **Command Palette and PowerToys Run** open at the right size on a monitor with another scale. Thanks to MaelDLO.
- **Extensions that draw with letters** are shown in Command Palette with their shape.

## 0.8.0 - 2027-01-01

### New

- **PowerToys Run loads the plugins the community makes**, the same files made for PowerToys: add the .zip in Settings, or leave them in the folder they already have. They run in a process of their own, which only exists if you use one.
- **Paste with AI** in Advanced Paste: say what to do with the copied text, and see the result before pasting it. It is off until you set it up, with your own key or with a model on your computer.
- **Light Switch** can follow your monitors: one theme with an external monitor connected, the other with only the built-in screen.
- **Portable mode:** the settings in a folder beside the program, to carry it on a USB drive.
- **Power Display** disconnects and connects a monitor without touching its cable, and gives it back the windows it had.
- **Awake** has its own icon next to the clock, to turn it on and off with a click.
- **Everything:** while it is open, PowerToys Run and Command Palette search files with it.
- **Workspaces** opens each application on its virtual desktop.
- **Advanced Paste** does not take the focus, so the menus and dialogs of your program stay open.

### Fixes

- **Find My Mouse and Mouse Highlighter** read the opacity that older versions of PowerToys saved apart: the screen no longer goes solid black.
- **Command Palette** opens with its shortcut although another program, such as a dictation tool, takes the `Alt` key first. Thanks to aman-2882.
- **Command Palette** pastes only once your window has the focus again.
- **Light Switch** says that its lists show Power Display profiles, when there are none yet.
- **Active Window** no longer darkens a window when one of its dialogs opens.

## 0.7.0 - 2026-12-31

### New

- **Eight more languages:** Arabic, Russian, Polish, Turkish, Korean, Ukrainian, Dutch and Traditional Chinese. With them, ToysRust speaks sixteen. Choose yours in Settings › Startup and language.
- **Arabic**, translated by Jasim Alrawie, has every window from right to left.
- **Light Switch:** the schedule can wait while something is in full screen, or while an app you choose is in front. The taskbar has an option of its own, and can keep its accent color.
- **Grab And Move** works with fingers on touch screens and touchpads: hold the key, and one finger moves the window while two can resize it.
- **FancyZones** remembers the zone of each browser profile and each web app on its own.
- **Keyboard Manager:** sort the list from A to Z or from Z to A.

### Fixes

- **Texts** that stayed in English in the other languages are translated.
- **Chinese and Japanese** characters are drawn in the shape of the chosen language.
- **Home** shows the whole title of the news, whatever its length.

## 0.6.0 - 2026-12-30

### New

- **Settings:** General is now a group of thirteen pages, Settings, with many more options. The list of pages is in the guide.
- **Shortcuts:** every shortcut of ToysRust on one page, with a search, the conflicts and a button to go back to the default. They can be left to full-screen programs, or to the programs you choose.
- **Backup:** automatic copies every day or week, any copy can be restored, everything can be exported to one file for another computer, and there is a button to start again.
- **Privacy:** what uses the network and which histories are kept, with a button to clear each one.
- **Changed settings:** what you have set differently from the defaults, to go to it or put it back.
- **Diagnostics:** checks that repair what they find, and a report to paste in an issue, without your name or your computer's.
- **Appearance:** an accent color of your own, a black background for OLED screens and ready-made looks for the transparency.
- **The icon by the clock:** choose what each click does, or hide it. Quick Access can have three, four or five columns.
- **Notifications** can keep quiet while something is in full screen.
- **Updates:** choose how often to look for a new version, or skip one.
- **FancyZones:** send a window straight to a zone by its number.
- **Power Display:** shortcuts for more and less brightness, for you to set.
- **PowerRename:** `$PARENT_FOLDER_NAME` writes the name of the folder.
- **A star:** now and then, a card in Settings reminds you that you can give ToysRust one on GitHub.

### Fixes

- **Quick Access** opens at the first click on its icon, without a wait, and always closes with a click elsewhere.
- **Shortcuts** with the key below `Esc` use that key on every keyboard. On the Spanish one, the zones editor, Workspaces and Window Hopper were on `Ñ`.
- **Keyboard Manager** and Mouse Without Borders no longer take a key as held after locking the computer or answering Windows' request for permission.
- **FancyZones** keeps the layouts of two equal monitors when Windows swaps their numbers.
- **Mouse Without Borders** sends the right button to a computer with its mouse buttons swapped.
- **Light Switch** brings back the accent color of the taskbar with the dark theme, and applies the profile of a theme that changes while Windows starts.
- **Peek** opens Markdown and SVG files that used to close it.
- **Updating:** if copying the new version fails, the old one is put back.
- **Hosts File Editor** does not write back lines that another program has changed.
- **PowerToys Run** tells milli from mega when converting units.
- **Command Palette:** a bookmark can be a program with spaces in its path and arguments.
- **Damaged files** of options or backups are set aside instead of getting in the way.
- **Texts** fit in every language in the tour, PowerRename, Quick Access and the zones editor.

## 0.5.0 - 2026-12-29

### New

- **Hot Corners:** rest the pointer in a corner of the screen to show the desktop, open Task View, lock the computer and more.
- **Mute Microphone:** `Win+Shift+A` turns off every microphone, whatever app is using it, with a sign on the screen while they are off.
- **Audio Switch:** `Ctrl+Alt+F11` sends the sound to the next device, from the speakers to the headphones and back, and `Ctrl+Alt+F7` changes the microphone. Keep `Ctrl+Alt` down and press again to go on to the next.
- **Active Window:** a border around the window in use and, if you like, the rest of the screen darker (`Win+Ctrl+Shift+F`).
- **Keys On Screen:** the shortcuts you press, in large letters, for presentations and recordings (`Win+Shift+K`). What you type stays out unless you ask for it.
- **Told apart:** the utilities that only ToysRust has carry a mark, and the Welcome window presents them.
- **Shortcut Guide:** drag it by its title and it stays where you leave it. It is shorter, and has a tab with the shortcuts of ToysRust, as you have set them.
- **PowerToys Run:** the letters that match are in bold, the programs of the desktop and the commands of the PATH are found, and a program can be given arguments (`code --new-window`).
- **Command Palette:** files are found by name, the clipboard history shows its pictures, and the calculator remembers its results. Drag it, resize it, give it its own theme, open a result with `Alt+1` to `Alt+9`, and set the options of each extension.
- **ARM64:** a version of its own for computers with an ARM processor.

### Fixes

- **Shortcuts** work again and again without letting go of `Ctrl`, `Alt`, `Shift` or `Win`.
- **Light Switch** tells every window again once Windows has renewed its colors, and the open windows of ToysRust follow the theme at once.
- **Shortcuts** come back by themselves when Windows stops sending keys to ToysRust.
- **Peek:** a space typed while looking for a file by its name no longer opens the preview.
- **PowerRename** follows the files it has just renamed, to rename them again.
- **Image Resizer** never loses the original if something goes wrong while saving.
- **Command Palette:** what is pinned from inside a page shows at home and in the dock, the dock goes behind full-screen apps, and deleting a bookmark asks first.
- **Run as administrator** keeps the arguments of the shortcut, and new environment variables reach what ToysRust opens.
- **Menus** are dark when Windows is, also the one of the icon by the clock.
- **The numbers over the taskbar** show with Shortcut Guide only while its taskbar shortcuts are in view.
- **Function keys** and those of the number pad are written with their name in every shortcut.
- **Escape** closes Advanced Paste and the Color Picker editor, and Keyboard Manager asks before deleting.

## 0.4.0 - 2026-12-28

### New

- **Meet Bricky:** the brick of the logo has a name, and shows you around ToysRust the first time. The tour is also in General.
- **Power Display:** hide a monitor from its card and bring it back with the eye, undo and redo your changes (`Ctrl+Z`, `Ctrl+Y`), and rest the pointer on an icon to read what it changes.
- **Shortcut Guide:** the shortcuts of Windows are in your language, and those of more than 40 programs come inside. The bar can be dragged, the list glides, and the whole name of each program shows under the pointer.
- **Quick Access:** each icon says what its utility does and its shortcut. Choose which icons appear and in what order in General. The window is as tall as what it shows.
- **More settings:** text size, wide scrollbars and the sound of notifications.
- **Command line:** `--help` and `--version`.

### Fixes

- **Installing** works with the file as it is downloaded: it no longer has to be called `toysrust.exe`.
- **Opened by hand,** ToysRust shows its window, also when it was already running.
- **Touchpads:** Shortcut Guide follows small turns, and the brightness, the magnifiers of Color Picker and ZoomIt and the tolerance of Screen Ruler move little by little.
- **Large text** shrinks to fit before it is cut.
- **Power Display** opens and closes reliably, and takes the place of one left behind by an older version.
- **Slow network folders** no longer hold up PowerToys Run and Command Palette.
- Windows paint only what changed.

## 0.3.3 - 2026-12-28

### Releases

- **Built on GitHub:** each release is built by GitHub Actions from this repository, with an attestation anyone can check with `gh attestation verify`.
- **One file:** the release is a single `.exe`, with everything inside.
- **VirusTotal:** every release is scanned, and the reports are linked at the end of its notes.

## 0.3.2 - 2026-12-28

### Fixes

- **Glass:** the opacity goes all the way down to 0 %. It used to stop at around 70 % without saying so; now a note tells you when texts may be hard to read.
- **Power Display:** monitors that do not report what they can do (some LG UltraGear among them) are no longer left out without a word. The flyout says why, with the risk, and a button asks them anyway (the maximum compatibility mode of the settings).
- **Windows that opened behind:** Peek, the Color Picker editor, Advanced Paste, Hosts, Environment Variables, Registry Preview, Workspaces and the windows opened from the tiles now come to the front.
- **Mouse Without Borders:** the Reconnect and Toggle Easy Mouse shortcuts work while no other computer is connected.

## 0.3.1 - 2026-12-28

### Fixes

- **Welcome:** a picture of our own on the first page, the ToysRust logo on a pile of toy bricks.
- **Report a bug** opens ToysRust's page for a new issue on GitHub, and nothing else.

## 0.3.0 - 2026-12-28

### New

- **Asks before updating:** when a new version is found, a window asks whether to install it now. ToysRust then restarts by itself.
- **One file:** a release is now a single `toysrust.exe`; it carries the File Explorer add-ons and writes them beside itself.
- **Sharp pictures:** the welcome window and the settings pages have new drawings, sharp at any scale and in light and dark themes.
- **ToysRust links:** help, documentation and bug reports open ToysRust's pages on GitHub. The tray menu has Settings, Documentation, Report a bug and Exit, as PowerToys.

### Fixes

- The program's properties show its real version.
- The welcome page of Command Palette shows its shortcut.

## 0.2.0 - 2026-12-28

### New

- **Glass and acrylic:** choose the material of the windows and of the flyouts in General: as PowerToys, none, Mica, Mica Alt, Acrylic or an adjustable Glass (tint, frost, saturation and opacity), optionally solid when maximized. It turns solid by itself when Windows transparency is off, in high contrast or on battery saver. The Quick Accent bar has its acrylic background.
- **Peek:** HTML, Markdown, PDF, SVG and code files are shown in a web view (when WebView2 is installed), plus SQLite files, drives and special folders.
- **Command Palette:** third-party extensions and the dock.
- **ZoomIt:** trim recorded videos and save screenshots as WebP.
- **Mouse Without Borders:** an optional service to keep sharing the mouse and keyboard on the lock and sign-in screens. It is off unless you turn it on, and uninstalling ToysRust removes it.
- **Install and updates:** `toysrust.exe --install` (or "Install on this computer" in General) installs ToysRust for your user, without administrator rights. The installed copy checks the GitHub releases once a day and can download and install them.

### Differences with PowerToys

- The only network connection is the daily check for updates of the installed copy; no diagnostic data is sent.

## 0.1.0 - 2026-12-28

PowerToys rewritten in Rust: the same utilities, settings files and shortcuts, in a small program
that only loads what is turned on.

### Highlights

- **Window management:** FancyZones with its editor, Always On Top, Crop And Lock, Grab And Move, Workspaces and Window Hopper.
- **Mouse and keyboard:** the mouse utilities, Mouse Without Borders, Keyboard Manager and Quick Accent.
- **Tools:** PowerToys Run, Color Picker, Text Extractor, Screen Ruler, ZoomIt, Advanced Paste, Awake, Light Switch and Shortcut Guide.
- **Files:** Peek, PowerRename, Image Resizer, File Locksmith, New+ and the File Explorer add-ons.
- **Advanced:** the editors of Hosts, Environment Variables and Registry Preview, and Command Not Found.

### This version

- **Welcome to ToysRust:** a guide to every utility, shown the first time ToysRust starts and from the navigation of the settings.
- **What's new:** these notes, shown after an update unless you turn them off in General.
- **Quick Access:** a click on the tray icon opens the flyout with your shortcuts to the utilities and all their switches.
- **ToysRust options** in General: accent color, animations, compact view, notifications and opening on the last page. The search box offers the pages visited last, and each utility can go back to its default settings, with undo.
- **Eight languages** and support for screen readers, the keyboard, high contrast and larger text.

### Differences with PowerToys

- ToysRust never connects to the network, so it does not look for updates or send diagnostic data.
