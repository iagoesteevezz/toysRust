//! Copies of the settings, taking them to another computer, starting again and the folder they are in.
use super::*;
use crate::{backup::{self, By, Done, Files}, modules::zoomit};
use std::path::Path;
use windows::Win32::{System::Registry::*, UI::Shell::{Common::COMDLG_FILTERSPEC, *}};

/// What a question is about.
enum Ask {
    /// A copy of the folder, from that moment.
    Restore(i64, PathBuf),
    Import(PathBuf),
    StartAgain,
}

#[derive(Default)]
pub struct State {
    /// Read when first shown.
    pub folder: Option<PathBuf>,
    status: Option<(Tone, String)>,
    /// The folder dialog runs on a thread of its own.
    picking: Option<Receiver<PathBuf>>,
    /// The expander, closed by the user or opened.
    restore: Option<bool>,
    /// The list of copies, read when first shown.
    copies: Option<Vec<(i64, PathBuf)>>,
    list: bool,
    /// The dialog to save or open a file: (whether it saves, the answer).
    file: Option<(bool, Receiver<PathBuf>)>,
    ask: Option<Ask>,
}

impl State {
    pub fn picked(&mut self) {
        // The folder may have changed while the window was away.
        self.copies = None;
        let Some(Ok(dir)) = self.picking.as_ref().map(Receiver::try_recv) else { return };
        self.picking = None;
        let data = sys::wide(&dir.to_string_lossy());
        let saved = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, backup::KEY, backup::VALUE, REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32) };
        self.status = saved.ok().err().map(|e| (Tone::Bad, e.to_string()));
        self.folder = Some(dir);
    }
}

/// The system's dialog to save the settings in a file, or to choose one with that ending (or several: `png;*.jpg`), on a thread of its own.
pub fn pick_file(owner: isize, save: bool, kind: &str, end: &str) -> Receiver<PathBuf> {
    let (send, receive) = channel();
    let (kind, all, end) = (sys::wide(kind), sys::wide(&format!("*.{end}")), sys::wide(end));
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let chosen = || -> Result<PathBuf> {
            let dialog: IFileDialog = if save {
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?
            } else {
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?
            };
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(kind.as_ptr()), pszSpec: PCWSTR(all.as_ptr()) }])?;
            if save {
                dialog.SetDefaultExtension(PCWSTR(end.as_ptr()))?;
                dialog.SetFileName(w!("ToysRust.ptb"))?;
            }
            dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
            dialog.Show(Some(HWND(owner as _)))?;
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_string().unwrap_or_default();
            CoTaskMemFree(Some(name.0 as _));
            Ok(path.into())
        };
        if let Ok(path) = chosen() {
            let _ = send.send(path);
        }
    });
    receive
}

fn computer() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

fn bad_file() -> (Tone, String) {
    (Tone::Bad, tr("This file is not a copy of settings, or it is damaged.", "Este archivo no es una copia de ajustes o está dañado.").into())
}

impl Settings {
    pub(super) fn backup_page(&mut self, ui: &mut Ui, c: &mut Col) {
        let private = self.data.private;
        let root = self.data.store.root.clone();
        // A private instance keeps its copies beside its own settings.
        let folder = self.host_page.backup.folder.get_or_insert_with(|| if private { root.with_extension("backups") } else { backup::folder() }).clone();
        self.backup_answers(ui);
        self.backup(ui, c, &folder);
        if let Some((tone, text)) = &self.host_page.backup.status {
            c.y += ui.info(c.x, c.y + 2., c.w, *tone, text) + 4.;
        }
        self.automatic_cards(ui, c);
        self.copies_card(ui, c, &folder);
        self.file_cards(ui, c);

        let shown = root.to_string_lossy().into_owned();
        let button = tr("Open folder", "Abrir carpeta");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E8B7}'), desc: &shown, control, ..Card::new(tr("Settings files", "Archivos de ajustes")) });
        if ui.button(id_of(2, "folder"), at, button, None, Button::Standard, true) {
            let path = sys::wide(&shown);
            unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), None, None, SW_SHOWNORMAL) };
        }
        // The installed copy keeps to the user's folders.
        if !private && !crate::install::installed() && !crate::store::packaged() && !self.host.is_invalid() {
            self.portable_card(ui, c);
        }

        let desc = tr("Puts every setting back as it came. What you made yourself stays.", "Devuelve cada ajuste a como venía. Lo que has creado tú se queda.");
        let button = tr("Start again…", "Empezar de cero…");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E7A7}'), desc, control, ..Card::new(tr("Start again", "Empezar de cero")) });
        if ui.button(id_of(2, "start-again"), at, button, None, Button::Standard, true) {
            self.ask(ui, Ask::StartAgain);
        }
        self.question(ui, &folder);
    }

    fn portable_card(&mut self, ui: &mut Ui, c: &mut Col) {
        let folder = crate::app::portable();
        let desc = tr("Keeps the settings in a folder beside the program, to carry them with it on a USB drive. ToysRust restarts.", "Guarda los ajustes en una carpeta junto al programa, para llevarlos con él en una memoria USB. ToysRust se reinicia.");
        let what = Card { art: Art::Glyph('\u{E88E}'), desc, ..Card::new(tr("Portable mode", "Modo portátil")) };
        if cards::switch_card(ui, id_of(2, "portable"), c, what, folder.is_some(), false) {
            let root = &self.data.store.root;
            let done = std::env::current_exe().and_then(|exe| {
                match folder {
                    Some(folder) => crate::portable::turn_off(folder)?,
                    None => crate::portable::turn_on(&exe, root, &crate::cmdpal::settings::folder(root, false))?,
                }
                self.start_as_ours(&exe)
            });
            ui.close |= done.is_ok();
            self.data.error = done.err().map(|e| e.to_string());
        }
    }

    fn backup(&mut self, ui: &mut Ui, c: &mut Col, folder: &Path) {
        let labels = [res("General_SettingsBackupAndRestore_ButtonBackup.Content"), res("General_SettingsBackupAndRestore_ButtonRestore.Content")];
        let widths = labels.map(|l| ui.button_width(l, None));
        let desc = tr("Restoring applies the latest backup of the folder.", "Restaurar aplica la última copia de la carpeta.");
        let what = Card { art: Art::Glyph('\u{E777}'), desc, control: widths[0] + widths[1] + 8., ..Card::new(res("General_SettingsBackupAndRestore.Header")) };
        let open = self.host_page.backup.restore.unwrap_or(true);
        let (at, now) = cards::expander(ui, id_of(2, "restore-card"), c, what, open);
        self.host_page.backup.restore = Some(now);
        let root = self.data.store.root.clone();
        if ui.button(id_of(2, "backup"), rect(at.x, at.y, widths[0], at.h), labels[0], None, Button::Standard, true) {
            self.host_page.backup.status = Some(match backup::back_up(&root, folder, now_seconds(), &computer()) {
                Ok(Done::Yes) => (Tone::Good, res("General_SettingsBackupAndRestore_BackupComplete").into()),
                Ok(Done::Nothing) => (Tone::Info, res("General_SettingsBackupAndRestore_NothingToBackup").into()),
                Ok(Done::Missing) => (Tone::Warn, res("General_SettingsBackupAndRestore_NoSettingsFilesFound").into()),
                Err(e) => (Tone::Bad, e),
            });
            self.host_page.backup.copies = None;
        }
        if ui.button(id_of(2, "restore"), rect(at.x + widths[0] + 8., at.y, widths[1], at.h), labels[1], None, Button::Standard, true) {
            self.host_page.backup.status = Some(match backup::restore(&root, folder) {
                Ok(Done::Yes) => (Tone::Good, tr("Settings restored.", "Ajustes restaurados.").into()),
                Ok(Done::Nothing) => (Tone::Info, res("General_SettingsBackupAndRestore_NothingToRestore").into()),
                Ok(Done::Missing) => (Tone::Warn, res("General_SettingsBackupAndRestore_NoBackupsFound").into()),
                Err(e) => (Tone::Bad, e),
            });
            self.data.reload();
        }
        if now {
            let shown = folder.to_string_lossy();
            let change = res("General_SettingsBackupAndRestore_ButtonSelectLocation.Text");
            let control = ui.button_width(change, None);
            let at = cards::card(ui, c, &Card { desc: &shown, control, ..Card::new(res("General_SettingsBackupAndRestoreLocationText.Header")) });
            // Writing the registry is left to the real instance.
            if ui.button(id_of(2, "backup-folder"), at, change, None, Button::Standard, !self.data.private && crate::app::portable().is_none()) {
                self.host_page.backup.picking = Some(pick(sys::host().0 as isize, true));
            }
            cards::close(c);
        }
    }

    fn automatic_cards(&mut self, ui: &mut Ui, c: &mut Col) {
        let words = ["never", "day", "week"];
        let names = [tr("Never", "Nunca"), tr("Every day", "Cada día"), tr("Every week", "Cada semana")];
        let chosen = words.iter().position(|w| self.data.own["backup_every"] == *w).unwrap_or(0);
        let control = ui.dropdown_width(&names);
        let desc = tr("Made on their own in the same folder, only if something changed.", "Se hacen solas en la misma carpeta, solo si algo ha cambiado.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E823}'), desc, control, ..Card::new(tr("Automatic copies", "Copias automáticas")) });
        if let Some(n) = ui.dropdown(id_of(2, "backup-every"), at, &names, Some(chosen), true) {
            self.data.save_own("backup_every", json!(words[n]));
        }
        let names = backup::KEEP.map(|k| k.to_string());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let keep = backup::KEEP.iter().position(|k| self.data.own["backup_keep"] == *k).unwrap_or(1);
        let control = ui.dropdown_width(&names);
        let desc = tr("Older automatic ones are deleted; the ones you make yourself are not counted.", "Las automáticas más antiguas se borran; las que haces tú no cuentan.");
        let enabled = chosen != 0;
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E74D}'), desc, control, enabled, ..Card::new(tr("Automatic copies to keep", "Copias automáticas que se guardan")) });
        if let Some(n) = ui.dropdown(id_of(2, "backup-keep"), at, &names, Some(keep), enabled) {
            self.data.save_own("backup_keep", json!(backup::KEEP[n]));
        }
    }

    fn copies_card(&mut self, ui: &mut Ui, c: &mut Col, folder: &Path) {
        let copies = self.host_page.backup.copies.get_or_insert_with(|| backup::copies(folder)).clone();
        let desc = match copies.first() {
            Some(last) => tr("Latest: {}", "Última: {}").replace("{}", &date_time(last.0)),
            None => res("General_SettingsBackupAndRestore_NoBackupsFound").to_string(),
        };
        let what = Card { art: Art::Glyph('\u{E81C}'), desc: &desc, ..Card::new(tr("Saved copies", "Copias guardadas")) };
        let (_, open) = cards::expander(ui, id_of(2, "copies"), c, what, self.host_page.backup.list);
        self.host_page.backup.list = open;
        if !open {
            return;
        }
        let button = tr("Restore…", "Restaurar…");
        for (n, (time, path)) in copies.into_iter().enumerate() {
            let control = ui.button_width(button, None);
            let title = date_time(time);
            let at = cards::card(ui, c, &Card { control, ..Card::new(&title) });
            if ui.button(id_of(2, ("copy", n)), at, button, None, Button::Standard, true) {
                self.ask(ui, Ask::Restore(time, path));
            }
        }
        cards::close(c);
    }

    fn file_cards(&mut self, ui: &mut Ui, c: &mut Col) {
        let rows = [
            (true, '\u{EDE1}', tr("Export settings", "Exportar ajustes"), tr("All of them in one file, to take to another computer.", "Todos en un archivo, para llevarlos a otro equipo."), tr("Export…", "Exportar…")),
            (false, '\u{E8B5}', tr("Import settings", "Importar ajustes"), tr("From a file exported here or from a backup.", "Desde un archivo exportado aquí o desde una copia."), tr("Import…", "Importar…")),
        ];
        for (save, glyph, title, desc, button) in rows {
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { art: Art::Glyph(glyph), desc, control, ..Card::new(title) });
            if ui.button(id_of(2, ("file", save)), at, button, None, Button::Standard, self.host_page.backup.file.is_none()) {
                self.host_page.backup.file = Some((save, pick_file(sys::host().0 as isize, save, tr("Settings copy", "Copia de ajustes"), "ptb")));
                ui.wake_at(ui.now + 200.);
            }
        }
    }

    /// What the file dialog answered.
    fn backup_answers(&mut self, ui: &mut Ui) {
        let Some((save, answer)) = &self.host_page.backup.file else { return };
        let save = *save;
        match answer.try_recv() {
            Ok(path) => {
                self.host_page.backup.file = None;
                if save {
                    self.export_settings(&path);
                } else {
                    self.ask(ui, Ask::Import(path));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.host_page.backup.file = None,
            Err(_) => ui.wake_at(ui.now + 200.),
        }
    }

    fn export_settings(&mut self, path: &Path) {
        self.host_page.backup.status = Some(match backup::export_to(&self.data.store.root, path, now_seconds(), &computer()) {
            Ok(Done::Yes) => (Tone::Good, tr("Settings exported.", "Ajustes exportados.").into()),
            Ok(_) => (Tone::Warn, res("General_SettingsBackupAndRestore_NoSettingsFilesFound").into()),
            Err(e) => (Tone::Bad, e),
        });
    }

    fn ask(&mut self, ui: &mut Ui, ask: Ask) {
        // A file is read before asking, so that a bad one is told at once.
        if let Ask::Import(path) = &ask
            && backup::load(path).is_err()
        {
            self.host_page.backup.status = Some(bad_file());
            return;
        }
        self.host_page.backup.ask = Some(ask);
        ui.open(id_of(2, "question"), false);
    }

    fn question(&mut self, ui: &mut Ui, folder: &Path) {
        let owner = id_of(2, "question");
        let Some(ask) = &self.host_page.backup.ask else { return };
        let saved = tr("Your current settings are saved first in a copy in {}.", "Antes se guarda una copia de tus ajustes actuales en {}.").replace("{}", &folder.to_string_lossy());
        let (title, text, yes) = match ask {
            Ask::Restore(time, _) => (
                tr("Restore this copy?", "¿Restaurar esta copia?"),
                tr("The settings of the copy from {} replace the ones you have.", "Los ajustes de la copia del {} sustituyen a los que tienes.").replace("{}", &date_time(*time)),
                tr("Restore", "Restaurar"),
            ),
            Ask::Import(_) => (
                tr("Import these settings?", "¿Importar estos ajustes?"),
                tr("They replace yours, and may include shortcuts that open programs: import only files you trust.", "Sustituyen a los tuyos y pueden incluir atajos que abren programas: importa solo archivos de confianza.").to_string(),
                tr("Import", "Importar"),
            ),
            Ask::StartAgain => (
                tr("Start again?", "¿Empezar de cero?"),
                tr("Every setting goes back to how it came, also which utilities are on. Your layouts, workspaces, remapped keys, templates, image sizes, language and ZoomIt's options stay.", "Todos los ajustes vuelven a como venían, también qué utilidades están activadas. Se quedan tus diseños, espacios de trabajo, teclas reasignadas, plantillas, tamaños de imagen, el idioma y las opciones de ZoomIt.").to_string(),
                tr("Start again", "Empezar de cero"),
            ),
        };
        let text = format!("{text}\n\n{saved}");
        let height = ui.paragraph_height(&text, BODY, 480f32.min(ui.size.0 - 32.) - 48.);
        let buttons = [(yes, Button::Accent, true), (tr("Cancel", "Cancelar"), Button::Standard, true)];
        let hit = ui.dialog(owner, title, 480., height, &buttons, |ui, r| {
            ui.label = Default::default();
            ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
        });
        if let Some(n) = hit {
            ui.close_popup();
            if let Some(ask) = self.host_page.backup.ask.take()
                && n == 0
            {
                self.answer(ask, folder);
            }
        }
    }

    /// Does what was confirmed, after saving what there is so that it can be undone.
    fn answer(&mut self, ask: Ask, folder: &Path) {
        let root = self.data.store.root.clone();
        let done = backup::back_up_as(&root, folder, now_seconds(), &computer(), By::Safety).and_then(|_| match &ask {
            Ask::Restore(_, path) | Ask::Import(path) => backup::load(path).and_then(|files: Files| backup::replace(&root, &files)),
            Ask::StartAgain => self.start_again(),
        });
        self.data.reload();
        prefs::apply(&self.data.own);
        self.host_page.backup.copies = None;
        self.host_page.backup.status = Some(match done {
            Ok(()) => {
                let text = tr("Done. The previous settings are in a copy in {}.", "Hecho. Los ajustes de antes están en una copia en {}.");
                (Tone::Good, text.replace("{}", &folder.to_string_lossy()))
            }
            Err(e) => (Tone::Bad, e),
        });
    }

    /// Every utility as its page's "Restore defaults" leaves it, and then the general ones.
    fn start_again(&mut self) -> std::result::Result<(), String> {
        const SIZES: &str = "imageresizer_sizes";
        for (i, info) in ALL.iter().enumerate() {
            // ZoomIt's are in the registry, which no copy holds: they could not be got back.
            if info.key == zoomit::KEY {
                continue;
            }
            let file = self.data.store.module_path(info.key);
            let sizes = Store::read(&file).ok().and_then(|v| v["properties"].get(SIZES).cloned());
            self.data.reset(i);
            if let Some(sizes) = sizes {
                Store::update(&file, |d| d["properties"][SIZES] = sizes).map_err(|e| e.to_string())?;
            }
            if let Some(e) = self.data.error.take() {
                return Err(e);
            }
        }
        let general = self.data.store.general_path();
        let mut new = json!({});
        if let Some(version) = Store::read(&general).unwrap_or_default().get("powertoys_version") {
            new["powertoys_version"] = version.clone();
        }
        Store::write(&general, &new).map_err(|e| e.to_string())?;
        // What is not a choice: the accent to give back to the taskbar, and the star already answered.
        prefs::update(&self.data.store.root, |d| {
            if let Some(o) = d.as_object_mut() {
                o.retain(|k, _| k == "accent_on_taskbar" || k == "ask_star");
            }
        })
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{backup::{automatic_run, back_up, copies, export_to, load, replace, zip}, settings_ui::tests::{click, start, temp}};
    use std::fs;

    fn put(root: &Path, name: &str, v: Value) {
        Store::write(&root.join(name), &v).unwrap();
    }
    fn get(root: &Path, name: &str) -> Value {
        Store::read(&root.join(name)).unwrap()
    }

    #[test]
    fn automatic_copies_delete_only_automatic_copies() {
        let (root, dir) = (temp("auto-root"), temp("auto-dir"));
        let day = 86400;
        let start_at = 1_700_000_000;
        put(&root, "settings.json", json!({"n": 0}));
        assert_eq!(automatic_run(&root, &dir, &json!({}), start_at, "PC"), Ok(Done::Nothing));
        assert!(copies(&dir).is_empty(), "never, unless asked");
        // One made by hand, and things that only look like copies.
        assert_eq!(back_up(&root, &dir, start_at - 90 * day, "PC"), Ok(Done::Yes));
        let others = ["notes.txt", "settings_1.ptb", "settings_abc.ptb", "old settings_2.ptb"];
        others.iter().for_each(|n| fs::write(dir.join(n), "mine").unwrap());
        fs::create_dir_all(dir.join("settings_3.ptb")).unwrap();
        let own = json!({"backup_every": "day", "backup_keep": 5});
        let mut made = 0;
        for n in 1..=8 {
            put(&root, "settings.json", json!({ "n": n }));
            let now = start_at + n * day;
            assert_eq!(automatic_run(&root, &dir, &own, now, "PC"), Ok(Done::Yes));
            // Not again before a day, however much changes.
            put(&root, "settings.json", json!({"n": n, "more": 1}));
            assert_eq!(automatic_run(&root, &dir, &own, now + 3600, "PC"), Ok(Done::Nothing));
            put(&root, "settings.json", json!({ "n": n }));
            made += 1;
        }
        assert_eq!(made, 8);
        // Nothing changed: no copy, even when due.
        assert_eq!(automatic_run(&root, &dir, &own, start_at + 30 * day, "PC"), Ok(Done::Nothing));
        // The five newest automatic ones and the one made by hand, however old.
        assert_eq!(copies(&dir).iter().filter(|c| c.0 > 0).count(), 6);
        assert_eq!(copies(&dir).last().map(|c| c.0 <= 0), Some(true), "the fake ones stay");
        assert!(others.iter().all(|n| dir.join(n).exists()) && dir.join("settings_3.ptb").is_dir());
        assert!(copies(&dir).iter().any(|c| c.0 == start_at - 90 * day));
        // Weekly waits a week.
        put(&root, "settings.json", json!({"n": 99}));
        let week = json!({"backup_every": "week"});
        assert_eq!(automatic_run(&root, &dir, &week, start_at + 14 * day, "PC"), Ok(Done::Nothing));
        assert_eq!(automatic_run(&root, &dir, &week, start_at + 15 * day, "PC"), Ok(Done::Yes));
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_exported_file_is_imported_and_a_hostile_one_is_not() {
        let (root, dir) = (temp("export-root"), temp("export-dir"));
        put(&root, "settings.json", json!({"theme": "dark", "powertoys_version": "1"}));
        put(&root, "FancyZones\\custom-layouts.json", json!({"layouts": [1]}));
        let file = dir.join("mine.ptb");
        assert_eq!(export_to(&root, &file, 1_700_000_000, "PC"), Ok(Done::Yes));
        put(&root, "settings.json", json!({"theme": "light", "new": 1, "powertoys_version": "2"}));
        replace(&root, &load(&file).unwrap()).unwrap();
        assert_eq!(get(&root, "settings.json"), json!({"theme": "dark", "powertoys_version": "2"}));

        for name in ["..\\settings.json", "a/../../settings.json", "C:\\settings.json", "\\settings.json", "a\\.. \\settings.json", "a\\..\\x.exe"] {
            fs::write(&file, zip(&[("settings.json", b"{}"), (name, b"{}")])).unwrap();
            assert!(load(&file).is_err(), "{name}");
        }
        // What is not settings is left out; what is not JSON, an object or a zip refuses the file.
        fs::write(&file, zip(&[("settings.json", b"{}"), ("run.bat", b"x"), ("FancyZones/", b"")])).unwrap();
        assert_eq!(load(&file).unwrap().keys().collect::<Vec<_>>(), ["settings.json"]);
        for bad in [zip(&[("settings.json", b"[1]")]), zip(&[("settings.json", b"{")]), zip(&[("run.bat", b"x")]), b"PK".to_vec()] {
            fs::write(&file, bad).unwrap();
            assert!(load(&file).is_err());
        }
        // Too big, packed or unpacked.
        fs::write(&file, vec![0; 17 << 20]).unwrap();
        assert!(load(&file).is_err());
        let big = vec![b' '; 14 << 20];
        fs::write(&file, zip(&[("a\\settings.json", &big[..]), ("b\\settings.json", &big), ("c\\settings.json", &big), ("d\\settings.json", &big), ("e\\settings.json", &big)])).unwrap();
        assert!(load(&file).is_err());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_chosen_copy_and_starting_again_can_be_undone() {
        let root = temp("start-again");
        let dir = root.with_extension("backups");
        let _ = fs::remove_dir_all(&dir);
        put(&root, "settings.json", json!({"theme": "dark", "powertoys_version": "1", "enabled": {"Peek": false}}));
        put(&root, "Image Resizer\\settings.json", json!({"properties": {"imageresizer_sizes": {"value": [1]}, "imageresizer_jpegQualityLevel": {"value": 5}}}));
        put(&root, "Workspaces\\workspaces.json", json!({"workspaces": [1]}));
        put(&root, "ToysRust\\settings.json", json!({"compact": true, "ask_star": 0}));
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Backup);
        let mut ui = start(&mut view, (1000., 4000.));
        click(&mut ui, &mut view, "Start again: Start again…");
        click(&mut ui, &mut view, "Cancel");
        assert!(!dir.exists() && get(&root, "settings.json")["theme"] == "dark");
        click(&mut ui, &mut view, "Start again: Start again…");
        click(&mut ui, &mut view, "Start again");
        assert_eq!(get(&root, "settings.json"), json!({"powertoys_version": "1"}));
        assert_eq!(get(&root, "Image Resizer\\settings.json"), json!({"properties": {"imageresizer_sizes": {"value": [1]}}}));
        assert_eq!(get(&root, "Workspaces\\workspaces.json"), json!({"workspaces": [1]}));
        assert_eq!(get(&root, "ToysRust\\settings.json"), json!({"ask_star": 0}));
        assert_eq!(copies(&dir).len(), 1);
        // And back, from the list.
        click(&mut ui, &mut view, "Saved copies");
        let date = date_time(copies(&dir)[0].0);
        click(&mut ui, &mut view, &format!("{date}: Restore…"));
        click(&mut ui, &mut view, "Restore");
        assert_eq!(get(&root, "settings.json")["theme"], "dark");
        assert_eq!(get(&root, "ToysRust\\settings.json")["compact"], true);
        assert_eq!(get(&root, "Image Resizer\\settings.json")["properties"]["imageresizer_jpegQualityLevel"]["value"], 5);
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
