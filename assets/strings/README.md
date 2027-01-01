# PowerToys' texts

The words of Microsoft PowerToys, under its MIT license (see `THIRD-PARTY-NOTICES.md`), keyed by the
name of the resource: `Resources/X/Header` is `X.Header`.

| Files | From |
|---|---|
| `en.json` | `src/settings-ui/Settings.UI/Strings/en-us/Resources.resw` of the PowerToys repository |
| `es`, `fr`, `de`, `it`, `pt` (pt-BR), `ja`, `zh` (zh-CN), `ru`, `pl`, `tr`, `ko`, `uk`, `nl`, `tw` (zh-TW), `ar` (ar-SA), `cs` (cs-CZ) `.json` | `WinUI3Apps/PowerToys.Settings.pri` of PowerToys 0.103 |
| `<window>/<code>.json` | The window's own PRI in `WinUI3Apps` of PowerToys 0.103, English included |

| Folder | PRI |
|---|---|
| `advanced-paste` | `PowerToys.AdvancedPaste.pri` |
| `color-picker` | `PowerToys.ColorPickerUI.pri` |
| `environment-variables` | `PowerToys.EnvironmentVariables.pri` |
| `file-locksmith` | `PowerToys.FileLocksmithUI.pri` |
| `hosts` | `PowerToys.Hosts.pri` |
| `image-resizer` | `PowerToys.ImageResizer.pri` |
| `keyboard-manager` | `PowerToys.KeyboardManagerEditorUI.pri` |
| `measure-tool` | `PowerToys.MeasureToolUI.pri` |
| `peek` | `PowerToys.Peek.UI.pri` |
| `power-ocr` | `PowerToys.PowerOCR.pri` |
| `power-rename` | `PowerToys.PowerRename.pri` |
| `registry-preview` | `PowerToys.RegistryPreview.pri` |
| `shortcut-guide` | `PowerToys.ShortcutGuide.pri` |
| `workspaces-editor` | `PowerToys.WorkspacesEditor.pri` |

`PowerToys.PowerAccent.pri` and `KeyboardManagerEditor/resources.pri` hold no texts of PowerToys.
The texts of Windows' libraries in those files are left out.

To write them again, for each file:

    cargo run --example pri_dump -- <file.pri> <outdir>

`en.json` comes from the repository, so keep it when the file is `PowerToys.Settings.pri`.
The program packs only the Settings tables, and of those only the keys its code passes to `res` and
the ones listed in `keep.txt`. The folders are not packed yet.
