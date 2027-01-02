//! What ToysRust stores and when it uses the network.
use super::*;
use crate::{cmdpal, install, modules::advanced_paste::keep, run, settings_ui::{general::diagnostics::log_file, pages::KEPT_CLIPBOARD}};
use std::path::Path;

#[derive(Default)]
pub struct State {
    /// How much each history holds, counted when the page is opened.
    pub counts: Option<[u64; KEPT.len()]>,
    /// The one whose "Clear" is being confirmed.
    asking: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum History {
    Run,
    Sums,
    Recents,
    Colors,
    Renames,
    Accents,
    Zones,
    Pages,
    Clipboard,
    Log,
}

const KEPT: [History; 10] = [History::Run, History::Sums, History::Recents, History::Colors, History::Renames, History::Accents, History::Zones, History::Pages, History::Clipboard, History::Log];

impl History {
    fn title(self) -> &'static str {
        match self {
            Self::Run => tr("PowerToys Run history", "Historial de PowerToys Run"),
            Self::Sums => tr("Command Palette's calculator history", "Historial de la calculadora de Command Palette"),
            Self::Recents => tr("Command Palette's recent commands", "Comandos recientes de Command Palette"),
            Self::Colors => tr("Picked colors", "Colores capturados"),
            Self::Renames => tr("PowerRename's searches and replacements", "Búsquedas y sustituciones de PowerRename"),
            Self::Accents => tr("Quick Accent's most used characters", "Caracteres más usados de Quick Accent"),
            Self::Zones => tr("The last zone of each program", "La última zona de cada programa"),
            Self::Pages => tr("Recent pages of this window", "Páginas recientes de esta ventana"),
            Self::Clipboard => tr(KEPT_CLIPBOARD.0.0, KEPT_CLIPBOARD.0.1),
            Self::Log => tr("Error log", "Registro de errores"),
        }
    }

    fn desc(self) -> &'static str {
        match self {
            Self::Run => tr("What you have chosen and the commands you have run.", "Lo que has elegido y los comandos que has ejecutado."),
            Self::Sums => tr("Sums and their results.", "Operaciones y sus resultados."),
            Self::Recents => tr("Which commands you use, to put them first.", "Qué comandos usas, para ponerlos primero."),
            Self::Colors => tr("The history of Color Picker.", "El historial de Color Picker."),
            Self::Renames => tr("The texts you have typed to rename files.", "Los textos que has escrito para cambiar nombres de archivos."),
            Self::Accents => tr("How often you choose each one, to sort them.", "Cuántas veces eliges cada uno, para ordenarlos."),
            Self::Zones => tr("Where FancyZones puts each program back. Layouts are not touched.", "Dónde vuelve a colocar FancyZones cada programa. Los diseños no se tocan."),
            Self::Pages => tr("Offered in the search box.", "Se ofrecen en el cuadro de búsqueda."),
            Self::Clipboard => tr(KEPT_CLIPBOARD.1.0, KEPT_CLIPBOARD.1.1),
            Self::Log => tr("Only what went wrong, with the date.", "Solo lo que ha fallado, con la fecha."),
        }
    }
}

fn entries(path: &Path, of: impl Fn(&Value) -> usize) -> u64 {
    Store::read(path).map_or(0, |v| of(&v) as u64)
}

fn length(v: &Value) -> usize {
    v.as_array().map_or_else(|| v.as_object().map_or(0, |o| o.len()), Vec::len)
}

impl Settings {
    fn rename_files(&self) -> [PathBuf; 3] {
        let folder = self.data.store.root.join("PowerRename");
        ["search-mru.json", "replace-mru.json", "power-rename-last-run-data.json"].map(|f| folder.join(f))
    }

    fn accent_file(&self) -> PathBuf {
        self.data.store.root.join(crate::modules::quick_accent::KEY).join("UsageInfo.json")
    }

    /// How many entries, or for the log how many bytes.
    fn count(&self, history: History) -> u64 {
        let root = &self.data.store.root;
        let palette = || cmdpal::settings::folder(root, self.data.private);
        match history {
            History::Run => entries(&run::os::used_path(root), |v| length(&v["Records"])) + entries(&run::os::shell_path(root), |v| length(&v["Count"])),
            History::Sums => entries(&cmdpal::options::sums_path(&palette()), length),
            History::Recents => entries(&cmdpal::settings::state_path(&palette()), |v| length(&v["RecentCommands"]["History"])),
            History::Colors => entries(&root.join("ColorPicker").join("colorHistory.json"), length),
            History::Renames => {
                let [search, replace, last] = self.rename_files();
                let words = |v: &Value| v["MRUList"].as_array().into_iter().flatten().filter(|s| s.as_str().is_some_and(|s| !s.is_empty())).count();
                let typed = |v: &Value| ["SearchText", "ReplaceText"].into_iter().filter(|k| v[*k].as_str().is_some_and(|s| !s.is_empty())).count();
                entries(&search, words) + entries(&replace, words) + entries(&last, typed)
            }
            History::Accents => entries(&self.accent_file(), |v| length(&v["CharacterUsageCounters"])),
            History::Zones => entries(&root.join("FancyZones").join("app-zone-history.json"), |v| length(&v["app-zone-history"])),
            History::Pages => self.data.own["recent_pages"].as_array().map_or(0, Vec::len) as u64,
            History::Clipboard => keep::load(&keep::path(root), keep::now()).len() as u64,
            History::Log => std::fs::metadata(log_file(&self.data)).map_or(0, |m| m.len()),
        }
    }

    /// Empties a history and nothing else. Those a running utility holds are left as an empty list, which it reads.
    fn clear(&mut self, history: History) {
        let root = self.data.store.root.clone();
        let palette = cmdpal::settings::folder(&root, self.data.private);
        // A file that is not there has nothing to forget.
        let change = |path: PathBuf, f: &dyn Fn(&mut Value)| match path.exists() {
            true => Store::update(&path, |v| f(v)),
            false => Ok(()),
        };
        let empty = |path: PathBuf, v: Value| if path.exists() { Store::write(&path, &v) } else { Ok(()) };
        let r = match history {
            History::Run => change(run::os::used_path(&root), &|v| v["Records"] = json!({})).and(change(run::os::shell_path(&root), &|v| v["Count"] = json!({}))),
            History::Sums => empty(cmdpal::options::sums_path(&palette), json!([])),
            History::Recents => change(cmdpal::settings::state_path(&palette), &|v| v["RecentCommands"] = json!({"History": []})),
            History::Colors => empty(root.join("ColorPicker").join("colorHistory.json"), json!([])),
            History::Renames => self.rename_files().into_iter().try_for_each(|f| if f.exists() { std::fs::remove_file(f) } else { Ok(()) }),
            // Written even if it is not there: Quick Accent may hold counts it has not saved yet.
            History::Accents => Store::write(&self.accent_file(), &json!({"CharacterUsageCounters": {}, "CharacterUsageTimestamp": {}})),
            History::Zones => empty(root.join("FancyZones").join("app-zone-history.json"), json!({"app-zone-history": []})),
            History::Pages => crate::prefs::update(&root, |d| {
                if let Some(o) = d.as_object_mut() {
                    o.shift_remove("recent_pages");
                }
            }),
            History::Clipboard => keep::forget(&keep::path(&root)),
            History::Log => empty_log(&log_file(&self.data)),
        };
        self.data.done(r);
        self.host_page.privacy.counts = None;
    }

    pub(super) fn privacy_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.uses_network(ui, c);
        self.kept(ui, c);
        self.input(ui, c);
    }

    fn uses_network(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("What uses the network", "Qué usa la red"));
        ui.label = Default::default();
        let text = tr("ToysRust has no telemetry: it sends nothing about you or about how you use it.", "ToysRust no tiene telemetría: no envía nada sobre ti ni sobre cómo lo usas.");
        c.y += ui.info(c.x, c.y, c.w, Tone::Good, text) + 4.;
        let alone = !self.data.private && install::installed();
        let daily = match self.data.own["update_check"].as_str() {
            Some("week") if alone => tr("Asks GitHub once a week whether there is a new version.", "Pregunta una vez a la semana a GitHub si hay una versión nueva."),
            how if alone && how != Some("never") => tr("Asks GitHub once a day, and when this window opens, whether there is a new version.", "Pregunta a GitHub una vez al día, y al abrir esta ventana, si hay una versión nueva."),
            _ => tr("Asks GitHub for a new version only when you press the button.", "Solo pregunta a GitHub por una versión nueva cuando pulsas el botón."),
        };
        let downloads = self.data.general["download_updates_automatically"].as_bool().unwrap_or(true) && !crate::gpo::no_update_downloads();
        let state = if downloads { tr("It downloads it by itself.", "La descarga sola.") } else { tr("It does not download it by itself.", "No la descarga sola.") };
        let desc = if crate::store::packaged() { super::updates::by_store().to_string() } else { format!("{daily} {state}") };
        if cards::link_card(ui, id_of(2, "net-updates"), c, &Card { art: Art::Glyph('\u{E895}'), desc: &desc, ..Card::new(tr("Updates", "Actualizaciones")) }) {
            self.go(ui, Page::General(Part::Updates));
        }
        if let Some(i) = ALL.iter().position(|m| m.key == crate::modules::mouse_without_borders::KEY) {
            let on = if self.data.enabled(i) { tr("On.", "Activado.") } else { tr("Off.", "Desactivado.") };
            let desc = format!("{on} {}", tr("It talks only to your own computers, the ones you have paired.", "Solo habla con tus propios equipos, los que hayas emparejado."));
            if cards::link_card(ui, id_of(2, "net-mwb"), c, &Card { art: Art::Icon(catalog::entry(i).icon), desc: &desc, ..Card::new(catalog::name(i)) }) {
                self.go(ui, Page::Module(i));
            }
        }
        let others = [
            ('\u{E945}', tr("Paste with AI", "Pegar con IA"), tr("Off until you turn it on. It sends the copied text to the service you chose, only when you ask. With a program on this computer, the text does not leave it.", "Desactivado hasta que lo actives. Envía el texto copiado al servicio que elegiste, solo cuando lo pides. Con un programa de este equipo, el texto no sale de él.")),
            ('\u{E721}', tr("Web searches", "Búsquedas en la web"), tr("PowerToys Run and Command Palette only open your browser, and only when you choose the result.", "PowerToys Run y Command Palette solo abren tu navegador, y solo cuando eliges el resultado.")),
            ('\u{E81D}', tr("Your location", "Tu ubicación"), tr("Light Switch asks Windows for it only when you press the button to get it.", "Light Switch se la pide a Windows solo cuando pulsas el botón para obtenerla.")),
            ('\u{EA86}', tr("Command Palette extensions", "Extensiones de Command Palette"), tr("Those made by others are separate programs and may use the network on their own.", "Las hechas por otros son programas aparte y pueden usar la red por su cuenta.")),
            ('\u{EA86}', tr("PowerToys Run plugins", "Complementos de PowerToys Run"), tr("Those made by others may use the network on their own. The first one you add downloads .NET from Microsoft if this PC does not have it.", "Los hechos por otros pueden usar la red por su cuenta. El primero que añades descarga .NET de Microsoft si este PC no lo tiene.")),
        ];
        for (glyph, title, desc) in others {
            cards::card(ui, c, &Card { art: Art::Glyph(glyph), desc, ..Card::new(title) });
        }
        ui.label = Default::default();
    }

    fn kept(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("What is kept on this computer", "Qué se guarda en este equipo"));
        let counts = match self.host_page.privacy.counts {
            Some(counts) => counts,
            None => {
                let counts = KEPT.map(|h| self.count(h));
                self.host_page.privacy.counts = Some(counts);
                counts
            }
        };
        let button = tr("Empty", "Vaciar");
        let control = ui.button_width(button, None);
        let owner = id_of(2, "clear-history");
        for (n, (history, count)) in KEPT.into_iter().zip(counts).enumerate() {
            let size = match history {
                History::Log => format!("{} KB", count.div_ceil(1024)),
                _ => format!("{} {count}", tr("Entries:", "Entradas:")),
            };
            let desc = format!("{} {size}", history.desc());
            let at = cards::card(ui, c, &Card { desc: &desc, control, ..Card::new(history.title()) });
            ui.label = (format!("{button}: {}", history.title()), desc.clone());
            // Quick Accent saves its counts when it is turned off: there may be some with no file yet.
            let any = count > 0 || history == History::Accents;
            if ui.button(id_of(2, ("clear", n)), at, button, None, Button::Standard, any) {
                self.host_page.privacy.asking = n;
                ui.open(owner, false);
            }
        }
        ui.label = Default::default();
        let windows = tr("Windows' own clipboard history, which Command Palette and Advanced Paste also show, is cleared in Windows.", "El historial del portapapeles propio de Windows, que también muestran Command Palette y Advanced Paste, se borra en Windows.");
        c.y += ui.info(c.x, c.y + 2., c.w, Tone::Info, windows) + 4.;
        let r = cards::panel(ui, c, 36.);
        cards::web_link(ui, r.x + 16., r.cy(), tr("Windows clipboard settings", "Ajustes del portapapeles de Windows"), "ms-settings:clipboard");

        let history = KEPT[self.host_page.privacy.asking];
        let buttons = [(button, Button::Accent, true), (tr("Cancel", "Cancelar"), Button::Standard, true)];
        let title = history.title();
        let question = tr("This cannot be undone. Your settings stay as they are.", "Esto no se puede deshacer. Tus ajustes se quedan como están.");
        let height = ui.paragraph_height(question, BODY, ui.size.0.min(440.) - 80.);
        let hit = ui.dialog(owner, button, 440., height + 40., &buttons, |ui, r| {
            let y = r.y + ui.paragraph(title, STRONG, r.x, r.y, r.w, ui.th.ink) + 8.;
            ui.paragraph(question, BODY, r.x, y, r.w, ui.th.ink2);
        });
        if let Some(n) = hit {
            ui.close_popup();
            if n == 0 {
                self.clear(history);
            }
            ui.wake_at(ui.now);
        }
    }

    /// The utilities that are on and follow the keyboard or the mouse.
    fn input(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("What can see your keys and mouse", "Qué puede ver tu teclado y tu ratón"));
        ui.label = Default::default();
        let text = tr("A keyboard hook is always on to notice your shortcuts. Besides it, only these utilities that are on follow what you do. Nothing of it is saved or sent.",
            "Un enganche de teclado está siempre activo para reconocer tus atajos. Además de él, solo estas utilidades activadas siguen lo que haces. Nada de eso se guarda ni se envía.");
        c.y += ui.info(c.x, c.y, c.w, Tone::Info, text) + 4.;
        for (i, info) in ALL.iter().enumerate() {
            if !self.data.enabled(i) {
                continue;
            }
            if let Some((_, Some((en, es)))) = INPUT.iter().find(|w| w.0 == info.key) {
                cards::card(ui, c, &Card { art: Art::Icon(catalog::entry(i).icon), desc: tr(en, es), ..Card::new(catalog::name(i)) });
            }
        }
        ui.label = Default::default();
    }
}

/// Empties the log, if there is one.
pub(super) fn empty_log(path: &Path) -> std::io::Result<()> {
    if path.exists() { std::fs::write(path, "") } else { Ok(()) }
}

type Sees = Option<(&'static str, &'static str)>;

/// What each utility follows besides its shortcuts (see `watches_keys`, the hooks and raw input of each module).
/// Every module has its row, which a test checks.
const INPUT: &[(&str, Sees)] = &[
    ("AlwaysOnTop", None),
    ("Awake", None),
    ("ColorPicker", Some(("Mouse and keys, only while you are picking a color.", "Ratón y teclas, solo mientras capturas un color."))),
    ("FancyZones", Some(("Mouse and keys, while you drag a window or switch between those of a zone.", "Ratón y teclas, mientras arrastras una ventana o cambias entre las de una zona."))),
    ("FindMyMouse", Some(("Every key press, to notice Ctrl twice, and the mouse movement.", "Todas las pulsaciones, para reconocer Ctrl dos veces, y el movimiento del ratón."))),
    ("MouseHighlighter", Some(("Mouse clicks and movement, while highlighting is on.", "Clics y movimiento del ratón, mientras el resaltado está activo."))),
    ("MousePointerCrosshairs", Some(("Mouse movement, while the crosshairs are shown.", "Movimiento del ratón, mientras se ven las líneas."))),
    ("CursorWrap", Some(("Mouse movement, to take the pointer to the other edge.", "Movimiento del ratón, para llevar el puntero al otro borde."))),
    ("MouseButtonLock", Some(("Mouse buttons, to keep one held down for you.", "Botones del ratón, para mantener uno pulsado por ti."))),
    ("AutoHideCursor", Some(("Mouse movement, and every key press if it hides the pointer while you type.", "Movimiento del ratón, y todas las pulsaciones si oculta el puntero mientras escribes."))),
    ("AltWindowCycle", None),
    ("GrabAndMove", Some(("Mouse clicks and movement, to move and resize windows.", "Clics y movimiento del ratón, para mover y cambiar el tamaño de las ventanas."))),
    ("MouseJump", Some(("Mouse and keys, while its preview is open.", "Ratón y teclas, mientras su vista previa está abierta."))),
    ("MouseWithoutBorders", Some(("Keyboard and mouse, while connected, to send them to your other computer.", "Teclado y ratón, mientras hay conexión, para enviarlos a tu otro equipo."))),
    ("LightSwitch", None),
    ("TextExtractor", None),
    ("CropAndLock", None),
    ("AdvancedPaste", None),
    ("Keyboard Manager", Some(("Every key press, to apply your remappings.", "Todas las pulsaciones, para aplicar tus reasignaciones."))),
    ("QuickAccent", Some(("Every key press, to offer accents while you hold a letter.", "Todas las pulsaciones, para ofrecer acentos al mantener una letra."))),
    ("Measure Tool", None),
    ("Shortcut Guide", Some(("Every key press, if it opens by holding the Windows key.", "Todas las pulsaciones, si se abre al mantener la tecla Windows."))),
    ("Peek", None),
    ("File Explorer", None),
    ("PowerRename", None),
    ("Image Resizer", None),
    ("File Locksmith", None),
    ("NewPlus", None),
    ("Hosts", None),
    ("EnvironmentVariables", None),
    ("RegistryPreview", None),
    ("CmdNotFound", None),
    ("Workspaces", None),
    ("PowerToys Run", None),
    ("PowerDisplay", Some(("The mouse wheel, after the pointer has been over its icon next to the clock.", "La rueda del ratón, después de pasar el puntero por su icono junto al reloj."))),
    ("CmdPal", None),
    ("HotCorners", Some(("Mouse movement and buttons, if a corner does something.", "Movimiento y botones del ratón, si alguna esquina hace algo."))),
    ("MicMute", None),
    ("AudioSwitch", None),
    ("DropShelf", Some(("Mouse movement and buttons, if shaking the mouse opens the shelf.", "Movimiento y botones del ratón, si agitar el ratón abre la bandeja."))),
    ("ActiveWindow", None),
    ("KeysOnScreen", Some(("Every key press, while it is showing them on the screen.", "Todas las pulsaciones, mientras las muestra en pantalla."))),
    ("ReopenWindow", Some(("The windows you open and close, to remember the closed ones. Only in memory.", "Las ventanas que abres y cierras, para recordar las cerradas. Solo en la memoria."))),
    ("ZoomIt", Some(("Mouse and keys, while you zoom, draw or record.", "Ratón y teclas, mientras amplías, dibujas o grabas."))),
];

#[cfg(test)]
mod tests {
    use super::super::super::tests::{start, temp};
    use super::*;

    #[test]
    fn every_utility_has_its_row() {
        for info in ALL {
            assert_eq!(INPUT.iter().filter(|w| w.0 == info.key).count(), 1, "{}", info.key);
        }
        assert_eq!(INPUT.len(), ALL.len());
    }

    #[test]
    fn clearing_empties_each_history_and_nothing_else() {
        let root = temp("privacy");
        let palette = root.join("Microsoft.CmdPal");
        let used = run::os::used_path(&root);
        Store::write(&used, &json!({"Records": {"a": {}}})).unwrap();
        Store::write(&run::os::shell_path(&root), &json!({"Count": {"cmd": 2}, "other": 1})).unwrap();
        Store::write(&cmdpal::options::sums_path(&palette), &json!([{"Result": "2"}])).unwrap();
        Store::write(&cmdpal::settings::state_path(&palette), &json!({"RecentCommands": {"History": [{}]}, "kept": 1})).unwrap();
        Store::write(&root.join("ColorPicker").join("colorHistory.json"), &json!(["255|1|2|3"])).unwrap();
        Store::write(&root.join("PowerRename").join("search-mru.json"), &json!({"MRUList": ["a", ""]})).unwrap();
        Store::write(&root.join("QuickAccent").join("UsageInfo.json"), &json!({"CharacterUsageCounters": {"á": 1}})).unwrap();
        Store::write(&root.join("FancyZones").join("app-zone-history.json"), &json!({"app-zone-history": [{}]})).unwrap();
        Store::write(&prefs::path(&root), &json!({"recent_pages": ["Home"], "compact": true})).unwrap();
        keep::save(&keep::path(&root), &[keep::Entry { text: "copied".into(), time: keep::now() }]).unwrap();
        std::fs::create_dir_all(root.with_extension("log.d")).unwrap();
        std::fs::write(root.with_extension("log.d").join("toysrust.log"), "something\n").unwrap();

        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Privacy);
        start(&mut view, (1000., 4000.));
        let before = view.host_page.privacy.counts.unwrap();
        assert_eq!(before[..9], [2, 1, 1, 1, 1, 1, 1, 1, 1]);
        assert!(before[9] > 0);
        KEPT.into_iter().for_each(|h| view.clear(h));
        assert_eq!(KEPT.map(|h| view.count(h)), [0; 10]);
        assert_eq!(Store::read(&run::os::shell_path(&root)).unwrap()["other"], json!(1));
        assert_eq!(Store::read(&cmdpal::settings::state_path(&palette)).unwrap()["kept"], json!(1));
        assert_eq!(view.data.own["compact"], json!(true));
        std::fs::remove_dir_all(root.with_extension("log.d")).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
