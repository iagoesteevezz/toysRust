//! What PowerToys' window says about each utility: its name, icon, picture, documentation and place in
//! the navigation, in the order of `ShellPage.xaml`.
use crate::{app::tr, lang::res, modules::ALL};
use std::{collections::HashMap, sync::Mutex};

/// A text of PowerToys, asked for where it is written so that `build.rs` packs it.
pub type Res = fn() -> &'static str;

pub struct Entry {
    pub key: &'static str,
    name: Res,
    about: Res,
    pub icon: &'static str,
    /// Picture at the top of its page.
    pub picture: &'static str,
    /// Anchor of its section in docs/utilities.md, and the text of the link if PowerToys has one.
    learn: (&'static str, Option<Res>),
}

macro_rules! entry {
    ($key:literal, $name:expr, $about:expr, $icon:literal, $picture:literal, $anchor:literal, $learn:expr) => {
        Entry { key: $key, name: $name, about: $about, icon: $icon, picture: $picture, learn: ($anchor, $learn) }
    };
}
macro_rules! mouse {
    ($key:literal, $name:expr, $about:expr, $icon:literal) => {
        Entry { key: $key, name: $name, about: $about, icon: $icon, picture: "MouseUtils", learn: ("mouse-utilities", Some(|| res("LearnMore_MouseUtils.Text"))) }
    };
}

const ENTRIES: &[Entry] = &[
    entry!("AlwaysOnTop", || res("Shell_AlwaysOnTop.Content"), || res("AlwaysOnTop.ModuleDescription"), "AlwaysOnTop", "AlwaysOnTop", "always-on-top", Some(|| res("LearnMore_AlwaysOnTop.Text"))),
    entry!("Awake", || res("Shell_Awake.Content"), || res("Awake.ModuleDescription"), "Awake", "Awake", "awake", Some(|| res("LearnMore_Awake.Text"))),
    entry!("ColorPicker", || res("Shell_ColorPicker.Content"), || res("ColorPicker.ModuleDescription"), "ColorPicker", "ColorPicker", "color-picker", Some(|| res("LearnMore_ColorPicker.Text"))),
    entry!("FancyZones", || res("Shell_FancyZones.Content"), || res("FancyZones.ModuleDescription"), "FancyZones", "FancyZones", "fancyzones", Some(|| res("LearnMore_FancyZones.Text"))),
    mouse!("FindMyMouse", || res("MouseUtils_Enable_FindMyMouse.Header"), || res("MouseUtils_FindMyMouse.Description"), "FindMyMouse"),
    mouse!("MouseHighlighter", || res("MouseUtils_Enable_MouseHighlighter.Header"), || res("MouseUtils_MouseHighlighter.Description"), "MouseHighlighter"),
    mouse!("MousePointerCrosshairs", || res("MouseUtils_Enable_MousePointerCrosshairs.Header"), || res("MouseUtils_MousePointerCrosshairs.Description"), "MouseCrosshairs"),
    mouse!("CursorWrap", || res("MouseUtils_Enable_CursorWrap.Header"), || res("MouseUtils_CursorWrap.Description"), "CursorWrap"),
    mouse!("MouseButtonLock", || res("MouseUtils_Enable_MouseButtonLock.Header"), || res("MouseUtils_MouseButtonLock.Description"), "MouseButtonLock"),
    mouse!("AutoHideCursor", || res("MouseUtils_Enable_AutoHideCursor.Header"), || res("MouseUtils_AutoHideCursor.Description"), "CursorHide"),
    entry!("AltWindowCycle", || res("Shell_AltWindowCycle.Content"), || res("AltWindowCycle.ModuleDescription"), "WindowHopper", "WindowHopper", "window-hopper", None),
    entry!("Workspaces", || res("Shell_Workspaces.Content"), || res("Workspaces.ModuleDescription"), "Workspaces", "Workspaces", "workspaces", Some(|| res("LearnMore_Workspaces.Text"))),
    entry!("GrabAndMove", || res("Shell_GrabAndMove.Content"), || res("GrabAndMove.ModuleDescription"), "GrabAndMove", "GrabAndMove", "grab-and-move", Some(|| res("LearnMore_GrabAndMove.Text"))),
    mouse!("MouseJump", || res("MouseUtils_Enable_MouseJump.Header"), || res("MouseUtils_MouseJump.Description"), "MouseJump"),
    entry!("MouseWithoutBorders", || res("Shell_MouseWithoutBorders.Content"), || res("MouseWithoutBorders.ModuleDescription"), "MouseWithoutBorders", "MouseWithoutBorders", "mouse-without-borders", Some(|| res("LearnMore_MouseWithoutBorders.Text"))),
    entry!("LightSwitch", || res("Shell_LightSwitch.Content"), || res("LightSwitch.ModuleDescription"), "LightSwitch", "LightSwitch", "light-switch", Some(|| res("LearnMore_LightSwitch.Text"))),
    entry!("TextExtractor", || res("Shell_TextExtractor.Content"), || res("TextExtractor.ModuleDescription"), "TextExtractor", "TextExtractor", "text-extractor", Some(|| res("LearnMore_TextExtractor.Text"))),
    entry!("ZoomIt", || res("Shell_ZoomIt.Content"), || res("ZoomIt.ModuleDescription"), "ZoomIt", "ZoomIt", "zoomit", Some(|| res("LearnMore_ZoomIt.Text"))),
    entry!("CropAndLock", || res("Shell_CropAndLock.Content"), || res("CropAndLock.ModuleDescription"), "CropAndLock", "CropAndLock", "crop-and-lock", Some(|| res("LearnMore_CropAndLock.Text"))),
    entry!("AdvancedPaste", || res("Shell_AdvancedPaste.Content"), || res("AdvancedPaste.ModuleDescription"), "AdvancedPaste", "AdvancedPaste", "advanced-paste", Some(|| res("LearnMore_AdvancedPaste.Text"))),
    entry!("Keyboard Manager", || res("Shell_KeyboardManager.Content"), || res("KeyboardManager.ModuleDescription"), "KeyboardManager", "KBM", "keyboard-manager", Some(|| res("LearnMore_KBM.Text"))),
    entry!("QuickAccent", || res("Shell_QuickAccent.Content"), || res("QuickAccent.ModuleDescription"), "QuickAccent", "QuickAccent", "quick-accent", Some(|| res("LearnMore_QuickAccent.Text"))),
    entry!("Measure Tool", || res("Shell_MeasureTool.Content"), || res("MeasureTool.ModuleDescription"), "ScreenRuler", "ScreenRuler", "screen-ruler", Some(|| res("LearnMore_MeasureTool.Text"))),
    entry!("Shortcut Guide", || res("Shell_ShortcutGuide.Content"), || res("ShortcutGuide.ModuleDescription"), "ShortcutGuide", "ShortcutGuide", "shortcut-guide", Some(|| res("LearnMore_ShortcutGuide.Text"))),
    entry!("CmdPal", || res("Shell_CmdPal.Content"), || res("CmdPal_Description.Text"), "CmdPal", "CmdPal", "command-palette", Some(|| res("LearnMore_CmdPal.Text"))),
    entry!("PowerToys Run", || res("Shell_PowerLauncher.Content"), || res("PowerLauncher.ModuleDescription"), "PowerToysRun", "PowerToysRun", "powertoys-run", Some(|| res("LearnMore_Run.Text"))),
    entry!("Peek", || res("Shell_Peek.Content"), || res("Peek.ModuleDescription"), "Peek", "Peek", "peek", Some(|| res("LearnMore_Peek.Text"))),
    entry!("PowerDisplay", || res("Shell_PowerDisplay.Content"), || res("PowerDisplay.ModuleDescription"), "PowerDisplay", "PowerDisplay", "power-display", Some(|| res("LearnMore_PowerDisplay.Text"))),
    entry!("HotCorners", || tr("Hot Corners", "Esquinas activas"), || tr("Rest the pointer in a corner of the screen to show the desktop, lock the computer and more.", "Deja el puntero en una esquina de la pantalla para mostrar el escritorio, bloquear el equipo y más."), "HotCorners", "HotCorners", "hot-corners", None),
    entry!("MicMute", || tr("Mute Microphone", "Silenciar micrófono"), || tr("Turn off every microphone of the computer with a shortcut, in any call, and see that it is off.", "Apaga todos los micrófonos del equipo con un atajo, en cualquier llamada, y ve que está apagado."), "MicMute", "MicMute", "mute-microphone", None),
    entry!("AudioSwitch", || tr("Audio Switch", "Cambiar audio"), || tr("Change the speakers or the microphone in use with a shortcut, without opening Windows' settings.", "Cambia de altavoces o de micrófono con un atajo, sin abrir la configuración de Windows."), "AudioSwitch", "AudioSwitch", "audio-switch", None),
    entry!("ActiveWindow", || tr("Active Window", "Ventana activa"), || tr("Put a border around the window you are using, and darken the rest if you like.", "Pon un borde a la ventana que estás usando y, si quieres, oscurece el resto."), "ActiveWindow", "ActiveWindow", "active-window", None),
    entry!("KeysOnScreen", || tr("Keys On Screen", "Teclas en pantalla"), || tr("Shows the shortcuts you press, large, for a presentation, a class or a recording.", "Muestra en grande los atajos que pulsas, para una presentación, una clase o una grabación."), "KeysOnScreen", "KeysOnScreen", "keys-on-screen", None),
    entry!("ReopenWindow", || tr("Reopen Window", "Reabrir ventana"), || tr("Bring back the window you just closed with a shortcut: folders in the same place, programs started again.", "Recupera con un atajo la ventana que acabas de cerrar: las carpetas en el mismo sitio y los programas abiertos de nuevo."), "ReopenWindow", "ReopenWindow", "reopen-window", None),
    entry!("DropShelf", || tr("Drop Shelf", "Bandeja"), || tr("Shake the mouse while you drag to get a small shelf, leave things on it and drag them out wherever you need them.", "Agita el ratón mientras arrastras para sacar una pequeña bandeja, deja cosas en ella y sácalas donde las necesites."), "DropShelf", "DropShelf", "drop-shelf", None),
    entry!("PowerRename", || res("Shell_PowerRename.Content"), || res("PowerRename.ModuleDescription"), "PowerRename", "PowerRename", "powerrename", Some(|| res("LearnMore_PowerRename.Text"))),
    entry!("Image Resizer", || res("Shell_ImageResizer.Content"), || res("ImageResizer.ModuleDescription"), "ImageResizer", "ImageResizer", "image-resizer", Some(|| res("LearnMore_ImageResizer.Text"))),
    entry!("File Explorer", || res("FileExplorerPreview.ModuleTitle"), || res("FileExplorerPreview.ModuleDescription"), "FileExplorerPreview", "FileExplorerPreview", "file-explorer-add-ons", Some(|| res("LearnMore_PowerPreview.Text"))),
    entry!("File Locksmith", || res("Shell_FileLocksmith.Content"), || res("FileLocksmith.ModuleDescription"), "FileLocksmith", "FileLocksmith", "file-locksmith", Some(|| res("LearnMore_FileLocksmith.Text"))),
    entry!("NewPlus", || res("NewPlus_Product_Name.Content"), || res("NewPlus.ModuleDescription"), "NewPlus", "NewPlus", "new", Some(|| res("NewPlus_Learn_More.Text"))),
    entry!("Hosts", || res("Shell_Hosts.Content"), || res("Hosts.ModuleDescription"), "Hosts", "HostsFileEditor", "hosts-file-editor", Some(|| res("LearnMore_Hosts.Text"))),
    entry!("EnvironmentVariables", || res("Shell_EnvironmentVariables.Content"), || res("EnvironmentVariables.ModuleDescription"), "EnvironmentVariables", "EnvironmentVariables", "environment-variables", Some(|| res("LearnMore_EnvironmentVariables.Text"))),
    entry!("RegistryPreview", || res("Shell_RegistryPreview.Content"), || res("RegistryPreview.ModuleDescription"), "RegistryPreview", "RegistryPreview", "registry-preview", Some(|| res("LearnMore_RegistryPreview.Text"))),
    entry!("CmdNotFound", || res("Shell_CmdNotFound.Content"), || res("CmdNotFound.ModuleDescription"), "CommandNotFound", "CmdNotFound", "command-not-found", Some(|| res("LearnMore_CmdNotFound.Text"))),
];

pub fn entry(i: usize) -> &'static Entry {
    ENTRIES.iter().find(|e| e.key == ALL[i].key).unwrap_or(&ENTRIES[0])
}

/// The utilities of our own, which PowerToys does not have; their icons have the same names.
pub const NEW: [&str; 7] = ["HotCorners", "MicMute", "AudioSwitch", "ActiveWindow", "KeysOnScreen", "ReopenWindow", "DropShelf"];

pub fn is_new(key: &str) -> bool {
    NEW.contains(&key)
}

/// What the Welcome window and the General page say of them.
pub fn news() -> &'static str {
    tr("Besides the utilities of PowerToys, it brings new ones of its own: Hot Corners, Mute Microphone, Audio Switch, Active Window, Keys On Screen, Reopen Window and Drop Shelf.",
        "Además de las utilidades de PowerToys, trae otras nuevas propias: Esquinas activas, Silenciar micrófono, Cambiar audio, Ventana activa, Teclas en pantalla, Reabrir ventana y Bandeja.")
}

/// The name PowerToys shows.
pub fn name(i: usize) -> &'static str {
    let n = (entry(i).name)();
    if n.is_empty() { ALL[i].title } else { n }
}

pub fn about(i: usize) -> &'static str {
    (entry(i).about)()
}

/// (text, address) of the link to the documentation of the utility.
pub fn learn(i: usize) -> Option<(String, String)> {
    let (page, text) = entry(i).learn;
    text.map(|t| (t().to_string(), format!("{DOCS}{page}")))
}

/// Our user documentation, up to the anchor.
macro_rules! docs {
    ($anchor:literal) => {
        concat!("https://github.com/iagoesteevezz/toysRust/blob/main/docs/utilities.md#", $anchor)
    };
}
pub(crate) use docs;
const DOCS: &str = docs!("");

const ROBERT: &str = "Robert Mikhayelyan";
const KEVIN: &str = "Kevin Guo";
const WOX: &str = "Wox";
const MM: &str = "Mouse without Borders";

/// (text, address) of the credits PowerToys gives at the end of a page.
pub fn attribution(key: &str) -> Vec<(&'static str, &'static str)> {
    match key {
        "PowerToys Run" => vec![(WOX, "https://github.com/Wox-launcher/Wox/"), (res("Attribution_PowerLauncher_WindowWalker.Text"), "https://github.com/betsegaw/windowwalker/")],
        "ZoomIt" => vec![(res("Attribution_ZoomIt.Text"), "https://learn.microsoft.com/sysinternals/downloads/zoomit")],
        "Awake" => vec![(res("SecondaryLink_Awake.Text"), "https://awake.den.dev")],
        "ColorPicker" => vec![
            (res("Attribution_ColorPicker.Text"), "https://github.com/martinchrzan/ColorPicker/"),
            (res("Attribution_ColorPicker_UXConcept.Text"), "https://medium.com/@Niels9001/a-fluent-color-meter-for-powertoys-20407ededf0c"),
        ],
        "Measure Tool" => vec![(res("Attribution_Rooler.Text"), "https://github.com/peteblois/rooler")],
        "Shortcut Guide" => vec![(res("Attribution_ShortcutGuide.Text"), "https://noraajunker.ch")],
        "TextExtractor" => vec![(res("Attribution_TextExtractor.Text"), "https://github.com/TheJoeFin/Text-Grab")],
        "CropAndLock" => vec![(ROBERT, "https://github.com/robmikh"), (KEVIN, "https://github.com/kevinguo305")],
        "AltWindowCycle" => vec![(res("Attribution_AltWindowCycle.Text"), "https://github.com/wzhudev")],
        "MouseWithoutBorders" => vec![
            (MM, "http://aka.ms/mm"),
            (res("Attribution_MouseWithoutBorders_OriginalContributors.Text"), "https://github.com/microsoft/PowerToys/blob/main/COMMUNITY.md#mouse-without-borders-original-contributors"),
        ],
        "MouseUtils" => vec![
            (res("Attribution_MouseUtils_FindMyMouse.Text"), "https://devblogs.microsoft.com/oldnewthing/author/oldnewthing"),
            (res("Attribution_MouseUtils_MouseJump.Text"), "https://michael-clayton.com/projects/fancymouse.htm"),
        ],
        "QuickAccent" => vec![(res("Attribution_PowerAccent.Text"), "https://github.com/damienleroy/PowerAccent")],
        "Image Resizer" => vec![(res("Attribution_ImageResizer.Text"), "https://github.com/bricelam/ImageResizer/")],
        "File Explorer" => vec![
            (res("Attribution_PowerPreview_DeveloperFilePreview.Text"), "https://noraajunker.ch"),
            (res("Attribution_PowerPreview_FileFormats.Text"), "https://www.pedrolamas.com"),
        ],
        "NewPlus" => vec![(res("Attribution_NewPlus.Text"), "https://www.onegreatworld.com/products/productivity-plus-pack/")],
        "PowerRename" => vec![(res("Attribution_PowerRename.Text"), "https://github.com/chrdavis/SmartRename")],
        _ => Vec::new(),
    }
}

/// The utilities that share the "Mouse utilities" page, in the order of `MouseUtilsPage.xaml`, with
/// the resource of each section.
pub const MOUSE: [(&str, Res); 7] = [
    ("AutoHideCursor", || res("MouseUtils_AutoHideCursor.Header")),
    ("CursorWrap", || res("MouseUtils_CursorWrap.Header")),
    ("FindMyMouse", || res("MouseUtils_FindMyMouse.Header")),
    ("MouseButtonLock", || res("MouseUtils_MouseButtonLock.Header")),
    ("MouseHighlighter", || res("MouseUtils_MouseHighlighter.Header")),
    ("MouseJump", || res("MouseUtils_MouseJump.Header")),
    ("MousePointerCrosshairs", || res("MouseUtils_MousePointerCrosshairs.Header")),
];

pub fn is_mouse(key: &str) -> bool {
    MOUSE.iter().any(|m| m.0 == key)
}

/// An entry of a group of the navigation.
#[derive(Clone, Copy)]
pub enum Item {
    Module(&'static str),
    Mouse,
}

/// (name, icon, entries)
pub const GROUPS: [(Res, &str, &[Item]); 5] = {
    use Item::{Module as M, Mouse};
    [
        (|| res("Shell_TopLevelSystemTools.Content"), "SystemTools", &[M("AdvancedPaste"), M("Awake"), M("CmdPal"), M("ColorPicker"), M("LightSwitch"), M("PowerToys Run"), M("Measure Tool"), M("Shortcut Guide"), M("TextExtractor"), M("ZoomIt")]),
        (|| res("Shell_TopLevelWindowsAndLayouts.Content"), "WindowingAndLayouts", &[M("ActiveWindow"), M("AlwaysOnTop"), M("CropAndLock"), M("FancyZones"), M("GrabAndMove"), M("ReopenWindow"), M("AltWindowCycle"), M("Workspaces")]),
        (|| res("Shell_TopLevelInputOutput.Content"), "InputOutput", &[M("AudioSwitch"), M("HotCorners"), M("Keyboard Manager"), M("KeysOnScreen"), Mouse, M("MouseWithoutBorders"), M("MicMute"), M("PowerDisplay"), M("QuickAccent")]),
        (|| res("Shell_TopLevelFileManagement.Content"), "FileManagement", &[M("DropShelf"), M("File Explorer"), M("File Locksmith"), M("Image Resizer"), M("NewPlus"), M("Peek"), M("PowerRename")]),
        (|| res("Shell_TopLevelAdvanced.Content"), "Advanced", &[M("CmdNotFound"), M("EnvironmentVariables"), M("Hosts"), M("RegistryPreview")]),
    ]
};

/// The utilities of a group of the navigation, by their place in `ALL`.
pub fn modules_of(items: &'static [Item]) -> impl Iterator<Item = usize> {
    let keys = items.iter().flat_map(|item| match item {
        Item::Module(key) => vec![*key],
        Item::Mouse => MOUSE.iter().map(|m| m.0).collect(),
    });
    keys.filter_map(|key| ALL.iter().position(|m| m.key == key))
}

/// A text of PowerToys that talks about the program itself, with our name in it.
pub fn own(text: &'static str) -> &'static str {
    static MADE: Mutex<Option<HashMap<&'static str, &'static str>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    made.get_or_insert_with(HashMap::new).entry(text).or_insert_with(|| String::leak(text.replace(&["Microsoft ", "PowerToys"].concat(), "PowerToys").replace("PowerToys", "ToysRust")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every anchor the program links to is a heading of the documentation, as GitHub names them.
    #[test]
    fn every_documentation_link_has_its_section() {
        let anchor = |title: &str| title.to_lowercase().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect::<String>().replace(' ', "-");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = std::fs::read_to_string(root.join("docs/utilities.md")).unwrap();
        let anchors: Vec<String> = doc.lines().filter(|l| l.starts_with('#')).map(|l| anchor(l.trim_start_matches('#').trim())).collect();
        let mut used: Vec<String> = ENTRIES.iter().map(|e| e.learn.0.to_string()).collect();
        let files = ["src/settings_ui", "src/settings_ui/general"].into_iter().flat_map(|d| std::fs::read_dir(root.join(d)).unwrap());
        for file in files.filter(|f| f.as_ref().unwrap().path().is_file()) {
            let code = std::fs::read_to_string(file.unwrap().path()).unwrap();
            used.extend(code.split("docs!(\"").skip(1).filter_map(|s| s.split_once('"')).map(|s| s.0.to_string()).filter(|a| !a.is_empty()));
        }
        assert!(used.len() > ENTRIES.len());
        for a in used {
            assert!(anchors.contains(&a), "no section #{a}");
        }
    }

    #[test]
    fn every_module_has_an_entry_a_place_and_its_words() {
        for (i, info) in ALL.iter().enumerate() {
            assert_eq!(entry(i).key, info.key);
            assert!(!(entry(i).name)().is_empty() && !about(i).is_empty(), "{}", info.key);
            let placed = GROUPS.iter().flat_map(|g| g.2).filter(|it| match it {
                Item::Module(k) => *k == info.key,
                Item::Mouse => is_mouse(info.key),
            });
            assert_eq!(placed.count(), 1, "{}", info.key);
        }
        assert!(GROUPS.iter().all(|g| !(g.0)().is_empty()) && MOUSE.iter().all(|m| !(m.1)().is_empty()));
    }
}
