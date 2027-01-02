//! "Welcome to PowerToys" (`OobeWindow.xaml`, the pages of `OOBE/Views`) and "What's new"
//! (`ScoobeWindow.xaml`), each a window of its own. PowerToys reads the release notes from GitHub;
//! ours are `CHANGELOG.md`, packed in the program.
use super::{art, cards::Art, catalog::own, panel, shell::{NavItem, nav_item}, *};
use crate::{lang::res, ui::widgets::Kind as Button};
use windows::Win32::Globalization::{DATE_LONGDATE, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS};

const MOUSE: &str = "Mouse";

/// The pages after "Getting started", in the order of `OobeWindow.xaml`: (module, picture).
/// Those of utilities we do not have are left out; our own go first.
const PAGES: [[&str; 2]; 38] = [
    ["HotCorners", "HotCorners"], ["MicMute", "MicMute"], ["AudioSwitch", "AudioSwitch"], ["ActiveWindow", "ActiveWindow"], ["KeysOnScreen", "KeysOnScreen"], ["ReopenWindow", "ReopenWindow"], ["DropShelf", "DropShelf"],
    ["AdvancedPaste", "AdvancedPaste"], ["AlwaysOnTop", "AlwaysOnTop"], ["Awake", "Awake"], ["ColorPicker", "ColorPicker"], ["CmdPal", "CmdPal"],
    ["CmdNotFound", "CmdNotFound"], ["CropAndLock", "CropAndLock"], ["EnvironmentVariables", "EnvironmentVariables"], ["FancyZones", "FancyZones"],
    ["File Locksmith", "FileLocksmith"], ["File Explorer", "FileExplorer"], ["GrabAndMove", "GrabAndMove"], ["Hosts", "HostsFileEditor"],
    ["Image Resizer", "ImageResizer"], ["Keyboard Manager", "KBM"], ["LightSwitch", "LightSwitch"], [MOUSE, "MouseUtils"],
    ["MouseWithoutBorders", "MouseWithoutBorders"], ["NewPlus", "NewPlus"], ["Peek", "Peek"], ["PowerDisplay", "PowerDisplay"],
    ["PowerRename", "PowerRename"], ["PowerToys Run", "Run"], ["QuickAccent", "QuickAccent"], ["RegistryPreview", "RegistryPreview"],
    ["Measure Tool", "ScreenRuler"], ["Shortcut Guide", "ShortcutGuide"], ["TextExtractor", "TextExtractor"], ["AltWindowCycle", "WindowHopper"],
    ["Workspaces", "Workspaces"], ["ZoomIt", "ZoomIt"],
];

enum Block {
    Head(&'static str),
    /// A text of PowerToys, with its `**bold**`.
    Text(&'static str),
    /// The shortcut of a setting and what it does.
    Keys(&'static str, &'static str),
}

struct Guide {
    title: &'static str,
    about: &'static str,
    blocks: Vec<Block>,
    /// The text of the button that opens the utility.
    launch: Option<&'static str>,
}

fn guide(key: &str) -> Guide {
    use Block::{Head, Keys, Text};
    let how = || Head(res("Oobe_HowToUse.Text"));
    let start = || Head(res("Oobe_HowToLaunch.Text"));
    let tips = || Head(res("Oobe_TipsAndTricks.Text"));
    let g = |title, about, blocks| Guide { title, about, blocks, launch: None };
    let open = |title, about, blocks, launch| Guide { title, about, blocks, launch: Some(launch) };
    match key {
        "AdvancedPaste" => g(res("Oobe_AdvancedPaste.Title"), res("Oobe_AdvancedPaste.Description"), vec![how(),
            Keys("advanced-paste-ui-hotkey", res("Oobe_AdvancedPasteUI_HowToUse.Text")),
            Keys("paste-as-plain-hotkey", res("Oobe_AdvancedPastePlain_HowToUse.Text")),
            Keys("paste-as-markdown-hotkey", res("Oobe_AdvancedPasteMarkdown_HowToUse.Text")),
            Keys("paste-as-json-hotkey", res("Oobe_AdvancedPasteJson_HowToUse.Text"))]),
        "AlwaysOnTop" => g(res("Oobe_AlwaysOnTop.Title"), res("Oobe_AlwaysOnTop.Description"), vec![how(),
            Keys("hotkey", res("Oobe_AlwaysOnTop_HowToUse.Text")), tips(), Text(res("Oobe_AlwaysOnTop_TipsAndTricks.Text"))]),
        "Awake" => g(res("Oobe_Awake.Title"), res("Oobe_Awake.Description"), vec![how(), Text(res("Oobe_Awake_HowToUse.Text")),
            tips(), Text(res("Oobe_Awake_TipsAndTricks.Text"))]),
        "ColorPicker" => open(res("Oobe_ColorPicker.Title"), res("Oobe_ColorPicker.Description"), vec![how(),
            Keys("ActivationShortcut", res("Oobe_ColorPicker_HowToUse.Text")), tips(), Text(res("Oobe_ColorPicker_TipsAndTricks.Text"))],
            res("Launch_ColorPicker.Content")),
        "CmdPal" => g(res("Oobe_CmdPal.Title"), res("Oobe_CmdPal.Description"), vec![how(),
            Keys("Hotkey", res("Oobe_CmdPal_HowToUse.Text")), tips(), Text(res("Oobe_CmdPal_TipsAndTricks.Text"))]),
        "CmdNotFound" => g(res("Oobe_CmdNotFound.Title"), res("Oobe_CmdNotFound.Description"), vec![how(), Text(res("Oobe_CmdNotFound_HowToUse.Text"))]),
        "CropAndLock" => g(res("Oobe_CropAndLock.Title"), res("Oobe_CropAndLock.Description"), vec![how(),
            Keys("thumbnail-hotkey", res("Oobe_CropAndLock_HowToUse_Thumbnail.Text")),
            Keys("reparent-hotkey", res("Oobe_CropAndLock_HowToUse_Reparent.Text")),
            Keys("screenshot-hotkey", res("Oobe_CropAndLock_HowToUse_Screenshot.Text"))]),
        "EnvironmentVariables" => open(res("Oobe_EnvironmentVariables.Title"), res("Oobe_EnvironmentVariables.Description"), vec![],
            res("Launch_EnvironmentVariables.Content")),
        "FancyZones" => g(res("Oobe_FancyZones.Title"), res("Oobe_FancyZones.Description"), vec![how(), Text(res("Oobe_FancyZones_HowToUse.Text")),
            Keys("fancyzones_editor_hotkey", res("Oobe_FancyZones_HowToUse_Shortcut.Text")), tips(), Text(res("Oobe_FancyZones_TipsAndTricks.Text"))]),
        "File Locksmith" => g(res("Oobe_FileLocksmith.Title"), res("Oobe_FileLocksmith.Description"), vec![how(),
            Text(res("Oobe_FileLocksmith_HowToUse.Text")), tips(), Text(res("Oobe_FileLocksmith_TipsAndTricks.Text"))]),
        "File Explorer" => g(res("Oobe_FileExplorer.Title"), res("Oobe_FileExplorer.Description"), vec![
            Head(res("Oobe_HowToEnable.Text")), Text(res("Oobe_FileExplorer_HowToEnable.Text"))]),
        "GrabAndMove" => g(res("Oobe_GrabAndMove.Title"), res("Oobe_GrabAndMove.Description"), vec![how(),
            Text(res("Oobe_GrabAndMove_HowToUse.Text")), tips(), Text(res("Oobe_GrabAndMove_TipsAndTricks.Text"))]),
        "Hosts" => open(res("Oobe_Hosts.Title"), res("Oobe_Hosts.Description"), vec![], res("Launch_Hosts.Content")),
        "Image Resizer" => g(res("Oobe_ImageResizer.Title"), res("Oobe_ImageResizer.Description"), vec![start(),
            Text(res("Oobe_ImageResizer_HowToLaunch.Text")), tips(), Text(res("Oobe_ImageResizer_TipsAndTricks.Text"))]),
        "Keyboard Manager" => g(res("Oobe_KBM.Title"), res("Oobe_KBM.Description"), vec![Head(res("Oobe_HowToCreateMappings.Text")),
            Text(res("Oobe_KBM_HowToCreateMappings.Text")), tips(), Text(res("Oobe_KBM_TipsAndTricks.Text"))]),
        "LightSwitch" => g(res("Oobe_LightSwitch.Title"), res("Oobe_LightSwitch.Description"), vec![how(),
            Text(res("Oobe_LightSwitch_HowToUse.Text")), tips(), Text(res("Oobe_LightSwitch_TipsAndTricks.Text"))]),
        MOUSE => {
            let mut blocks = Vec::new();
            for (name, about) in [
                (res("Oobe_MouseUtils_CursorHide.Text"), res("Oobe_MouseUtils_CursorHide_Description.Text")),
                (res("Oobe_MouseUtils_CursorWrap.Text"), res("Oobe_MouseUtils_CursorWrap_Description.Text")),
                (res("Oobe_MouseUtils_FindMyMouse.Text"), res("Oobe_MouseUtils_FindMyMouse_Description.Text")),
                (res("Oobe_MouseUtils_MouseButtonLock.Text"), res("Oobe_MouseUtils_MouseButtonLock_Description.Text")),
                (res("Oobe_MouseUtils_MouseHighlighter.Text"), res("Oobe_MouseUtils_MouseHighlighter_Description.Text")),
                (res("Oobe_MouseUtils_MouseJump.Text"), res("Oobe_MouseUtils_MouseJump_Description.Text")),
                (res("Oobe_MouseUtils_MousePointerCrosshairs.Text"), res("Oobe_MouseUtils_MousePointerCrosshairs_Description.Text")),
            ] {
                blocks.extend([Head(name), Text(about)]);
            }
            g(res("Oobe_MouseUtils.Title"), res("Oobe_MouseUtils.Description"), blocks)
        }
        "MouseWithoutBorders" => g(res("Oobe_MouseWithoutBorders.Title"), res("Oobe_MouseWithoutBorders.Description"), vec![how(),
            Text(res("Oobe_MouseWithoutBorders_HowToUse.Text")), tips(), Text(res("Oobe_MouseWithoutBorders_TipsAndTricks.Text"))]),
        "NewPlus" => g(res("Oobe_NewPlus.Title"), res("Oobe_NewPlus.Description"), vec![how(), Text(res("Oobe_NewPlus_HowToUse.Text")),
            tips(), Text(res("Oobe_NewPlus_TipsAndTricks.Text"))]),
        "Peek" => g(res("Oobe_Peek.Title"), res("Oobe_Peek.Description"), vec![how(), Keys("ActivationShortcut", res("Oobe_Peek_HowToUse.Text"))]),
        "PowerDisplay" => open(res("Oobe_PowerDisplay.Title"), res("Oobe_PowerDisplay.Description"), vec![start(),
            Keys("activation_shortcut", res("Oobe_PowerDisplay_Activation.Text")), tips(), Text(res("Oobe_PowerDisplay_TipsAndTricks.Text"))],
            res("Launch_PowerDisplay.Content")),
        "PowerRename" => g(res("Oobe_PowerRename.Title"), res("Oobe_PowerRename.Description"), vec![how(),
            Text(res("Oobe_PowerRename_HowToUse.Text")), tips(), Text(res("Oobe_PowerRename_TipsAndTricks.Text"))]),
        "PowerToys Run" => open(res("Oobe_Run.Title"), res("Oobe_Run.Description"), vec![start(),
            Keys("open_powerlauncher", res("Oobe_Run_HowToLaunch.Text")), tips(), Text(res("Oobe_Run_TipsAndTricks.Text"))],
            res("Launch_Run.Content")),
        "QuickAccent" => g(res("Oobe_QuickAccent.Title"), res("Oobe_QuickAccent.Description"), vec![how(), Text(res("Oobe_QuickAccent_HowToUse.Text"))]),
        "RegistryPreview" => open(res("Oobe_RegistryPreview.Title"), res("Oobe_RegistryPreview.Description"), vec![how(),
            Text(res("Oobe_RegistryPreview_HowToUse.Text")), tips(), Text(res("Oobe_RegistryPreview_TipsAndTricks.Text"))],
            res("Launch_RegistryPreview.Content")),
        "Measure Tool" => g(res("Oobe_MeasureTool.Title"), res("Oobe_MeasureTool.Description"), vec![start(),
            Keys("ActivationShortcut", res("Oobe_MeasureTool_Activation.Text")), Text(res("Oobe_MeasureTool_HowToLaunch.Text"))]),
        "Shortcut Guide" => open(res("Oobe_ShortcutGuide.Title"), res("Oobe_ShortcutGuide.Description"), vec![start(),
            Keys("open_shortcutguide", res("Oobe_ShortcutGuide_HowToLaunch.Text"))], res("Launch_ShortcutGuide.Content")),
        "TextExtractor" => g(res("Oobe_TextExtractor.Title"), res("Oobe_TextExtractor.Description"), vec![how(),
            Keys("ActivationShortcut", res("Oobe_TextExtractor_HowToUse.Text")), tips(), Text(res("Oobe_TextExtractor_TipsAndTricks.Text"))]),
        "AltWindowCycle" => g(res("Oobe_AltWindowCycle.Title"), res("Oobe_AltWindowCycle.Description"), vec![how(),
            Keys("next_window_shortcut", res("Oobe_AltWindowCycle_HowToUse_Next.Text")),
            Keys("previous_window_shortcut", res("Oobe_AltWindowCycle_HowToUse_Previous.Text")),
            tips(), Text(res("Oobe_AltWindowCycle_TipsAndTricks.Text"))]),
        "Workspaces" => g(res("Oobe_Workspaces.Title"), res("Oobe_Workspaces.Description"), vec![how(), Text(res("Oobe_Workspaces_HowToUse.Text")),
            Keys("hotkey", res("Oobe_Workspaces_HowToUse_Shortcut.Text")), tips(), Text(res("Oobe_Workspaces_TipsAndTricks.Text"))]),
        "HotCorners" => g(tr("Hot Corners", "Esquinas activas"),
            tr("Flick the pointer into a corner of the screen and Task View, the desktop, the lock screen and more are right there. No keys to remember.",
                "Lleva el puntero a una esquina de la pantalla y tendrás a mano la Vista de tareas, el escritorio, la pantalla de bloqueo y más. Sin teclas que recordar."),
            vec![how(),
                Text(tr("Choose in its settings what each corner does, then rest the pointer in that corner.",
                    "Elige en su configuración qué hace cada esquina y deja el puntero quieto en ella.")),
                tips(),
                Text(tr("With several screens, only the corners where the desktop ends count, so moving from one screen to another triggers nothing.",
                    "Con varias pantallas solo cuentan las esquinas donde termina el escritorio, así que pasar de una pantalla a otra no activa nada."))]),
        "MicMute" => g(tr("Mute Microphone", "Silenciar micrófono"),
            tr("One shortcut turns off every microphone of the computer, whatever app is using it. Handy when somebody walks in during a call.",
                "Un atajo apaga todos los micrófonos del equipo, los use la aplicación que los use. Muy útil cuando alguien entra en mitad de una llamada."),
            vec![how(),
                Keys("activation_shortcut", tr("to turn off every microphone, or turn them on again.", "para apagar todos los micrófonos o volver a encenderlos.")),
                tips(),
                Text(tr("A microphone connected while they are off is muted too. In its settings you choose when the sign on the screen shows, and where.",
                    "Un micrófono que conectes mientras están apagados también queda silenciado. En su configuración eliges cuándo se muestra el indicador en pantalla y dónde."))]),
        "AudioSwitch" => g(tr("Audio Switch", "Cambiar audio"),
            tr("From the speakers to the headphones and back with a shortcut, without opening Windows' settings. Microphones too.",
                "De los altavoces a los auriculares y vuelta con un atajo, sin abrir la configuración de Windows. Y también con los micrófonos."),
            vec![how(),
                Keys("playback_shortcut", tr("to send the sound to the next device.", "para llevar el sonido al siguiente dispositivo.")),
                Keys("recording_shortcut", tr("to change to the next microphone.", "para cambiar al siguiente micrófono.")),
                tips(),
                Text(tr("Hold **Ctrl+Alt** and press the key again to go through the devices. In its settings you choose which ones take part.",
                    "Mantén **Ctrl+Alt** y vuelve a pulsar la tecla para ir pasando por los dispositivos. En su configuración eliges cuáles participan."))]),
        "DropShelf" => g(tr("Drop Shelf", "Bandeja"),
            tr("A place to leave what you are dragging while you look for where it goes: files, folders, text, links and pictures.",
                "Un sitio donde dejar lo que arrastras mientras buscas adónde va: archivos, carpetas, texto, enlaces e imágenes."),
            vec![how(),
                Text(tr("Start dragging something and shake the mouse: the shelf appears beside the pointer.", "Empieza a arrastrar algo y agita el ratón: la bandeja aparece junto al puntero.")),
                Keys("activation_shortcut", tr("to show or hide the shelf.", "para mostrar u ocultar la bandeja.")),
                tips(),
                Text(tr("What is on the shelf is kept until ToysRust closes. Your files stay where they are: dragging from the shelf copies or links them, and never moves them.",
                    "Lo que hay en la bandeja se conserva hasta que ToysRust se cierra. Tus archivos se quedan donde están: al arrastrarlos desde la bandeja se copian o se enlazan, nunca se mueven."))]),
        "ActiveWindow" => g(tr("Active Window", "Ventana activa"),
            tr("A border around the window you are using, so you never lose sight of it. It can darken everything else, too.",
                "Un borde alrededor de la ventana que estás usando, para no perderla de vista. También puede oscurecer todo lo demás."),
            vec![how(),
                Keys("activation_shortcut", tr("to turn it off, or on again.", "para desactivarla o volver a activarla.")),
                tips(),
                Text(tr("In its settings you choose the thickness and color of the border, how dark the rest of the screen gets and which apps are left out.",
                    "En su configuración eliges el grosor y el color del borde, cuánto se oscurece el resto de la pantalla y qué aplicaciones se excluyen."))]),
        "KeysOnScreen" => g(tr("Keys On Screen", "Teclas en pantalla"),
            tr("Shows the shortcuts you press in large letters, so everybody can follow a presentation, a class or a recording.",
                "Muestra en letras grandes los atajos que pulsas, para que todos puedan seguir una presentación, una clase o una grabación."),
            vec![how(),
                Keys("activation_shortcut", tr("to start showing your shortcuts, or stop.", "para empezar a mostrar tus atajos o dejar de hacerlo.")),
                tips(),
                Text(tr("What you type is not shown, only shortcuts and keys such as Enter or F5. There is an option to show the letters too: then passwords are seen as well.",
                    "Lo que escribes no se muestra, solo atajos y teclas como Entrar o F5. Hay una opción para mostrar también las letras: entonces se ven las contraseñas."))]),
        "ReopenWindow" => g(tr("Reopen Window", "Reabrir ventana"),
            tr("Closed a window by mistake? A shortcut brings it back where it was: the same folder, or the program started again.",
                "¿Has cerrado una ventana sin querer? Un atajo la devuelve donde estaba: la misma carpeta o el programa abierto de nuevo."),
            vec![how(),
                Keys("reopen_shortcut", tr("to reopen the window closed last.", "para reabrir la última ventana cerrada.")),
                Keys("list_shortcut", tr("to choose from those closed lately.", "para elegir entre las últimas cerradas.")),
                tips(),
                Text(tr("What you had not saved does not come back: the program starts again. The list is only in memory and is forgotten when ToysRust closes.",
                    "Lo que no habías guardado no vuelve: el programa empieza de nuevo. La lista solo está en la memoria y se olvida al cerrar ToysRust."))]),
        _ => g(res("Oobe_ZoomIt.Title"), res("Oobe_ZoomIt.Description"), vec![how(), Text(res("Oobe_ZoomIt_HowToUse.Text"))]),
    }
}

fn module(key: &str) -> Option<usize> {
    let key = if key == MOUSE { "FindMyMouse" } else { key };
    ALL.iter().position(|m| m.key == key)
}

const HERO: f32 = 320.;
/// The toy bricks piled under the logo, row by row from the top.
const ROWS: [usize; 4] = [3, 4, 5, 6];
const BRICKS: [u32; 6] = [0x2F8FE8, 0x30A46C, 0xF5A623, 0x8E6CEF, 0xE5484D, 0x14B8A6];

fn shade(c: u32, by: f32) -> Argb {
    let part = |s: u32| (((c >> s) & 0xFF) as f32 * by).min(255.) as u32;
    Argb::rgb(part(16) << 16 | part(8) << 8 | part(0))
}

/// A brick with two studs, its top at `y`.
fn brick(ui: &mut Ui, cx: f32, y: f32, color: u32) {
    let (w, h) = (64., 26.);
    let (body, top, side, line) = if ui.th.contrast {
        (ui.th.back, ui.th.back, ui.th.back, Some(ui.th.ink))
    } else {
        (shade(color, 1.), shade(color, 1.25), shade(color, 0.75), None)
    };
    for sx in [cx - 16., cx + 16.] {
        let stud = rect(sx - 8., y - 6., 16., 9.);
        ui.fill(stud, 3., top);
        if let Some(l) = line {
            ui.stroke(stud, 3., l, 1.);
        }
    }
    let r = rect(cx - w / 2., y, w, h);
    ui.fill(r, 5., body);
    ui.fill(rect(r.x, r.y + h - 6., w, 6.), 3., side);
    if let Some(l) = line {
        ui.stroke(r, 5., l, 1.);
    }
}

/// What both windows share: title bar, pane (a popup when narrow) and page.
fn frame<T>(ui: &mut Ui, view: &mut T, title: &str, pane_w: f32, pane: fn(&mut T, &mut Ui, Rect) -> bool, page: fn(&mut T, &mut Ui, Rect)) {
    let (w, h) = ui.size;
    let narrow = w < shell::NARROW;
    let side = if narrow { 0. } else { pane_w };
    if !narrow {
        pane(view, ui, rect(0., window::CAPTION, side, h - window::CAPTION - 4.));
    }
    page(view, ui, rect(side, window::CAPTION, w - side, h - window::CAPTION));
    let cy = window::CAPTION / 2.;
    let mut x = 16.;
    if narrow {
        let owner = id_of(8, "menu");
        ui.label = (tr("Menu", "Menú").to_string(), String::new());
        if ui.button(owner, rect(4., 8., 40., 32.), "", Some('\u{E700}'), Button::Subtle, true) {
            ui.open(owner, true);
        }
        ui.label = Default::default();
        ui.popup(owner, |ui, _| {
            let r = rect(0., window::CAPTION, pane_w.min(ui.size.0), ui.size.1 - window::CAPTION);
            ui.node(id_of(owner, "face"), r, Role::Handle, "", true, 0);
            ui.fill(r, 8., ui.th.flyout);
            ui.stroke(r, 8., ui.th.flyout_line, 1.);
            if pane(view, ui, r.inset(0., 4.)) {
                ui.close_popup();
            }
        });
        x = 52.;
    }
    super::mascot::logo(ui, id_of(8, "title"), 16., x + 8., cy);
    ui.say(title, CAPTION, x + 28., cy, w - x - 180., ui.th.ink);
    ui.caption_buttons();
}

fn footer(ui: &mut Ui, area: Rect, id: Id, glyph: char, label: &str) -> bool {
    let y = area.bottom() - 45.;
    ui.fill(rect(area.x + 16., y + 3., area.w - 32., 1.), 0., ui.th.line);
    let item = NavItem { art: Art::Glyph(glyph), label, current: false, child: false, group: None };
    nav_item(ui, id, rect(area.x + 4., y + 7., area.w - 8., 36.), &item)
}

pub struct Welcome {
    pub data: Data,
    host: HWND,
    /// Module of the page shown; none for "Getting started".
    pub page: Option<&'static str>,
    /// The icons already flew into place.
    introduced: bool,
}

impl Welcome {
    pub fn new(data: Data, host: HWND) -> Self {
        Self { data, host, page: None, introduced: false }
    }

    fn settings(&self, page: &str) {
        open_page(&self.data.store.root, self.data.private, self.host, page);
    }

    /// Returns true when a page was chosen.
    fn pane(&mut self, ui: &mut Ui, area: Rect) -> bool {
        let (x, w) = (area.x + 4., area.w - 8.);
        let mut chosen = None;
        ui.scroll_area(id_of(8, "side"), rect(area.x, area.y, area.w, area.h - 45.), |ui, top| {
            let mut y = top + 2.;
            let welcome = NavItem { art: Art::Icon("PowerToys"), label: res("Shell_Welcome.Content"), current: self.page.is_none(), child: false, group: None };
            if nav_item(ui, id_of(8, "welcome"), rect(x, y, w, 36.), &welcome) {
                chosen = Some(None);
            }
            y += 40.;
            for [key, _] in PAGES {
                let Some(i) = module(key) else { continue };
                let (icon, label) = if key == MOUSE { ("MouseUtils", res("Shell_MouseUtilities.Content")) } else { (catalog::entry(i).icon, catalog::name(i)) };
                let item = NavItem { art: Art::Icon(icon), label, current: self.page == Some(key), child: false, group: None };
                if nav_item(ui, id_of(8, key), rect(x, y, w, 36.), &item) {
                    chosen = Some(Some(key));
                }
                y += 40.;
            }
            y + 2.
        });
        if footer(ui, area, id_of(8, "news"), '\u{E789}', res("Shell_WhatsNew.Content")) {
            open_window(Window::WhatsNew, &self.data.store.root, self.data.private, self.host);
        }
        if let Some(page) = chosen {
            self.page = page;
            ui.scroll_to(id_of(8, "page"), 0.);
        }
        chosen.is_some()
    }

    fn content(&mut self, ui: &mut Ui, area: Rect) {
        match self.page {
            None => self.overview(ui, area),
            Some(key) => self.guide_page(ui, area, key),
        }
    }

    fn overview(&mut self, ui: &mut Ui, area: Rect) {
        let id = id_of(8, "intro");
        if !std::mem::replace(&mut self.introduced, true) {
            ui.replay(id, 600.);
        }
        let t = ui.anim(id, 1., 600.);
        ui.scroll_area(id_of(8, "page"), area, |ui, top| {
            let cx = area.cx();
            // Our own picture: the logo on a pile of toy bricks that fall into place.
            for (row, n) in ROWS.into_iter().enumerate() {
                let y = top + 128. + row as f32 * 32. - (1. - t) * (40. + row as f32 * 24.);
                for j in 0..n {
                    brick(ui, cx + (j as f32 - (n - 1) as f32 / 2.) * 68., y, BRICKS[(row * 2 + j) % BRICKS.len()]);
                }
            }
            super::logo(ui, 76., cx, top + 72. - (1. - t) * 20.);
            let (w, ink2) = ((area.w - 64.).min(720.), ui.th.ink2);
            let mut y = top + HERO + 4.;
            let title = own(res("Oobe_Overview_Title.Text"));
            let big = Style { size: 28., ..TITLE };
            let tw = ui.measure(title, big).min(w);
            ui.label = Default::default();
            ui.heading(title, big, cx - tw / 2., y + 18., tw + 1.);
            y += 48.;
            for line in own(res("Oobe_Overview_Description.Text")).lines().map(str::trim).filter(|l| !l.is_empty()) {
                // PowerToys' English text ends in "..".
                let line = if line.ends_with('。') { line.to_string() } else { format!("{}.", line.trim_end_matches('.')) };
                let width = (ui.measure(&line, BODY) + 1.).min(w);
                y += ui.paragraph(&line, BODY, cx - width / 2., y, width, ink2) + 8.;
            }
            // Too long for a line: the names go in another.
            for line in catalog::news().split_inclusive([':', '：']).map(str::trim) {
                let width = (ui.measure(line, BODY) + 1.).min(w);
                y += ui.paragraph(line, BODY, cx - width / 2., y, width, ink2);
            }
            y += 24.;
            let configure = own(res("Oobe_Overview_ConfigurePowerToysButton_Text.Text"));
            let docs = res("Oobe_Overview_DescriptionLinkText.Text");
            let (bw, lw) = (ui.button_width(configure, Some('\u{E713}')), ui.measure(docs, BODY));
            let start = (cx - (bw + lw + 16.) / 2.).max(area.x + 16.);
            if ui.button(id_of(8, "configure"), rect(start, y, bw, ROW), configure, Some('\u{E713}'), Button::Standard, true) {
                self.settings("Home");
            }
            if ui.link(id_of(8, "docs"), start + bw + 16., y + ROW / 2., docs) {
                cards::open_url(super::catalog::docs!("toysrust-utilities"));
            }
            y + ROW + 24.
        });
    }

    fn guide_page(&mut self, ui: &mut Ui, area: Rect, key: &'static str) {
        let Some(i) = module(key) else { return };
        let picture = PAGES.iter().find(|p| p[0] == key).map_or("", |p| p[1]);
        let hero = 280f32.min(area.h * 0.45);
        art::draw(ui, picture, rect(area.x, area.y, area.w, hero), 0.);
        let guide = guide(key);
        // The texts name the program; "PowerToys Run" is the name of the utility.
        let mine = |s: &'static str| if key == "PowerToys Run" { s } else { own(s) };
        ui.scroll_area(id_of(8, "page"), rect(area.x, area.y + hero, area.w, area.h - hero), |ui, top| {
            let (x, w, ink, ink2) = (area.x + 32., area.w - 64., ui.th.ink, ui.th.ink2);
            cards::title(ui, mine(guide.title), Style { size: 28., ..TITLE }, x, top + 40., w, catalog::is_new(key));
            let mut y = top + 68.;
            y += ui.markdown(mine(guide.about), BODY, x, y, w, ink2) + 20.;
            for block in &guide.blocks {
                match block {
                    Block::Head(text) => {
                        y += 4.;
                        ui.label = Default::default();
                        ui.heading(text, Style { size: 16., ..HEADING }, x, y + 11., w);
                        y += 30.;
                    }
                    Block::Text(text) => y += ui.markdown(mine(text), BODY, x, y, w, ink) + 12.,
                    Block::Keys(field, text) => {
                        // Like PowerToys, nothing is said of a shortcut that is not set.
                        let Some(keys) = self.data.shortcut(i, field) else { continue };
                        let kw = ui.caps_width(keys, 32.);
                        ui.caps(keys, x, y + 16., 32., false, 1.);
                        ui.node(id_of(8, field), rect(x, y, kw, 32.), Role::Text, &crate::ui::hotkey::describe(keys), true, 0);
                        let beside = w - kw - 12.;
                        if beside >= 220. {
                            let th = ui.markdown_height(mine(text), BODY, beside);
                            ui.markdown(mine(text), BODY, x + kw + 12., y + (32. - th).max(0.) / 2., beside, ink);
                            y += th.max(32.) + 12.;
                        } else {
                            y += 40. + ui.markdown(mine(text), BODY, x, y + 40., w, ink) + 12.;
                        }
                    }
                }
            }
            y += 8.;
            let mut bx = x;
            // To the next line if it does not fit.
            let mut place = |width: f32, y: &mut f32| {
                if bx > x && bx + width > x + w {
                    (bx, *y) = (x, *y + ROW + 8.);
                }
                let r = rect(bx, *y, width, ROW);
                bx += width + 8.;
                r
            };
            if let Some(label) = guide.launch {
                let at = place(ui.button_width(label, None), &mut y);
                let start = panel::how(key);
                if ui.button(id_of(8, "launch"), at, label, None, Button::Accent, self.data.enabled(i) && start.is_some())
                    && let Some(start) = start
                {
                    panel::launch(&self.data, self.host, i, start);
                }
            }
            let settings = res("OOBE_Settings.Content");
            let at = place(ui.button_width(settings, None), &mut y);
            if ui.button(id_of(8, "settings"), at, settings, None, Button::Standard, true) {
                self.settings(ALL[i].key);
            }
            if let Some((text, url)) = catalog::learn(i) {
                let at = place(ui.measure(&text, BODY) + 8., &mut y);
                if ui.link(id_of(8, "learn"), at.x + 4., at.cy(), &text) {
                    cards::open_url(&url);
                }
            }
            y + ROW + 24.
        });
    }
}

impl View for Welcome {
    fn view(&mut self, ui: &mut Ui) {
        frame(ui, self, own(res("OobeWindow_Title")), 296., Self::pane, Self::content);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal | Notice::Active(true) => self.data.reload(),
            Notice::SystemColors => ui.th = Theme::load(general::mode_of(&self.data.general)),
            _ => {}
        }
    }
}

// ---- What's new -------------------------------------------------------------

const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

struct Release {
    version: &'static str,
    /// (year, month, day)
    date: (u16, u16, u16),
    body: &'static str,
}

/// The sections of the changelog, each headed `## version - yyyy-mm-dd`, newest first.
fn releases(text: &'static str) -> Vec<Release> {
    text.split("\n## ")
        .skip(1)
        .filter_map(|section| {
            let (head, body) = section.split_once('\n')?;
            let (version, date) = head.trim().split_once(" - ")?;
            let mut parts = date.split('-').map(|n| n.parse().unwrap_or(0));
            let date = (parts.next()?, parts.next()?, parts.next()?);
            Some(Release { version, date, body })
        })
        .collect()
}

/// "December 28, 2026" as the language of the interface writes it.
pub(super) fn date((year, month, day): (u16, u16, u16), form: ENUM_DATE_FORMATS_FLAGS) -> String {
    use windows::Win32::{Foundation::SYSTEMTIME, Globalization::GetDateFormatEx};
    let lang = crate::lang::current();
    let tag = sys::wide(crate::lang::LANGS.iter().find(|l| l.0 == lang).map_or("en-US", |l| l.1));
    // Saudi Arabia writes dates in the Islamic calendar; the releases are read with those of GitHub.
    let tag = if crate::lang::rtl() { sys::wide("ar-AE") } else { tag };
    let time = SYSTEMTIME { wYear: year, wMonth: month, wDay: day, ..Default::default() };
    let mut out = [0u16; 80];
    let n = unsafe { GetDateFormatEx(PCWSTR(tag.as_ptr()), form, Some(&time), PCWSTR::null(), Some(&mut out), PCWSTR::null()) };
    if n > 0 { String::from_utf16_lossy(&out[..n as usize - 1]) } else { format!("{year}-{month:02}-{day:02}") }
}

/// The part of Markdown the changelog uses: `###` headings, `-` lists, paragraphs and `**bold**`.
fn notes(ui: &mut Ui, body: &str, x: f32, mut y: f32, w: f32) -> f32 {
    let (ink, mut text, mut bullet) = (ui.th.ink, String::new(), false);
    // An empty line at the end writes what is pending.
    for line in body.lines().map(str::trim).chain([""]) {
        let item = line.strip_prefix("- ");
        let head = line.strip_prefix("### ");
        if (line.is_empty() || item.is_some() || head.is_some()) && !text.is_empty() {
            let indent = if bullet { 20. } else { 0. };
            if bullet {
                ui.fill(rect(x + 6., y + 8., 5., 5.), 2.5, ink);
            }
            y += ui.markdown(&text, BODY, x + indent, y, w - indent, ink) + if bullet { 4. } else { 10. };
            text.clear();
        }
        if let Some(head) = head {
            ui.label = Default::default();
            ui.heading(head, Style { size: 16., ..HEADING }, x, y + 24., w);
            y += 44.;
        } else if !line.is_empty() {
            if text.is_empty() {
                bullet = item.is_some();
            } else {
                text.push(' ');
            }
            text.push_str(item.unwrap_or(line));
        }
    }
    y
}

pub struct News {
    pub data: Data,
    host: HWND,
    chosen: usize,
    releases: Vec<Release>,
}

impl News {
    pub fn new(data: Data, host: HWND) -> Self {
        Self { data, host, chosen: 0, releases: releases(CHANGELOG) }
    }

    fn pane(&mut self, ui: &mut Ui, area: Rect) -> bool {
        let (x, w) = (area.x + 4., area.w - 8.);
        let mut hit = false;
        ui.scroll_area(id_of(9, "side"), rect(area.x, area.y, area.w, area.h - 45.), |ui, top| {
            let mut y = top + 2.;
            for (n, release) in self.releases.iter().enumerate() {
                let r = rect(x, y, w, 52.);
                let (id, date, version) = (id_of(9, n), date(release.date, DATE_SHORTDATE), format!("ToysRust {}", release.version));
                ui.label = Default::default();
                let st = ui.node(id, r, Role::Nav(self.chosen == n), &format!("{date}, {version}"), true, id_of(9, "nav"));
                if self.chosen == n {
                    ui.fill(r, 4., ui.th.chosen);
                    ui.fill(rect(r.x, r.cy() - 8., 3., 16.), 1.5, ui.th.accent);
                } else if st.hover {
                    ui.fill(r, 4., ui.th.hover);
                }
                ui.say(&date, BODY, r.x + 12., r.y + 17., r.w - 16., ui.th.ink);
                ui.say(&version, CAPTION, r.x + 12., r.y + 36., r.w - 16., ui.th.ink2);
                ui.ring(st, r.inset(1., 1.), 4.);
                if ui.clicked(id) {
                    (self.chosen, hit) = (n, true);
                    ui.scroll_to(id_of(9, "page"), 0.);
                }
                y += 56.;
            }
            y + 2.
        });
        if footer(ui, area, id_of(9, "settings"), '\u{E713}', res("Scoobe_OpenSettings.Content")) {
            open(&self.data.store.root, self.data.private, self.host);
        }
        hit
    }

    fn content(&mut self, ui: &mut Ui, area: Rect) {
        let Some(release) = self.releases.get(self.chosen) else { return };
        ui.scroll_area(id_of(9, "page"), area, |ui, top| {
            let (x, w) = (area.x + 32., (area.w - 64.).min(1000.));
            ui.label = Default::default();
            ui.heading(&format!("ToysRust {}", release.version), Style { size: 28., ..TITLE }, x, top + 36., w);
            ui.say(&date(release.date, DATE_LONGDATE), BODY, x, top + 70., w, ui.th.ink2);
            notes(ui, release.body, x, top + 92., w) + 24.
        });
    }
}

impl View for News {
    fn view(&mut self, ui: &mut Ui) {
        frame(ui, self, own(res("ScoobeWindow_Title")), 186., Self::pane, Self::content);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        if let Notice::SystemColors = n {
            ui.th = Theme::load(general::mode_of(&self.data.general));
        }
    }
}

// ---- when they show by themselves -------------------------------------------

/// A file of our own: PowerToys' `last_version_run.json` would make each program think it was updated
/// every time the other one ran.
const LAST_VERSION: &str = "toysrust_last_version_run.json";

/// As PowerToys' runner: the first time the tour, also for whoever comes from PowerToys, and the release notes after an update
/// unless they are turned off. Remembers that it did.
pub fn first_window(root: &std::path::Path, version: &str, news_allowed: bool) -> Option<Window> {
    let first = !root.join(LAST_VERSION).exists();
    let updated = Store::read(&root.join(LAST_VERSION)).unwrap_or_default()["last_version"].as_str() != Some(version);
    if updated {
        log_err("remember the version", Store::write(&root.join(LAST_VERSION), &json!({ "last_version": version })));
    }
    if first {
        return Some(Window::Tour);
    }
    let general = Store::read(&Store { root: root.into() }.general_path()).unwrap_or_default();
    (updated && news_allowed && general["show_whats_new_after_updates"].as_bool() != Some(false)).then_some(Window::WhatsNew)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_its_words_and_picture() {
        assert!(ALL.iter().enumerate().all(|(i, _)| art::has(catalog::entry(i).picture)));
        for [key, picture] in PAGES {
            let g = guide(key);
            assert!(!g.title.is_empty() && !g.about.is_empty(), "{key}");
            assert!(g.blocks.iter().all(|b| !matches!(b, Block::Head("") | Block::Text("") | Block::Keys(_, ""))), "{key}");
            assert!(art::has(picture), "{key}");
        }
        for key in catalog::NEW {
            assert!(module(key).is_some() && PAGES.iter().any(|p| p[0] == key), "{key}");
        }
    }

    #[test]
    fn the_changelog_has_the_version_of_the_program() {
        let all = releases(CHANGELOG);
        assert_eq!(all[0].version, env!("CARGO_PKG_VERSION"));
        assert!(all.iter().all(|r| r.date.0 >= 2026 && (1..=12).contains(&r.date.1) && !r.body.trim().is_empty()));
    }

    #[test]
    fn the_tour_once_and_news_after_an_update() {
        let root = std::env::temp_dir().join(format!("toysrust-first-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let first = |v: &str, allowed| first_window(&root, v, allowed).map(|w| matches!(w, Window::Tour));
        assert_eq!(first("1", true), Some(true));
        assert_eq!(first("1", true), None);
        assert_eq!(first("2", true), Some(false));
        assert_eq!(first("3", false), None);
        Store::write(&root.join("settings.json"), &json!({"show_whats_new_after_updates": false})).unwrap();
        assert_eq!(first("4", true), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
