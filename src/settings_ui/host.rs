//! The General page, with the sections of PowerToys' `GeneralPage.xaml` that apply to us.
use super::{cards::{Art, Card, Col}, catalog::own, *};
use crate::{backup::{self, Done}, install, update::{self, Status}, lang::{self, LANGS, res}, ui::widgets::Kind as Button};
use std::{path::Path, sync::mpsc::{Receiver, channel}};
use windows::Win32::{System::{Com::*, Registry::*}, UI::Shell::*};

/// Where PowerToys remembers the folder of its backups.
const KEY: PCWSTR = w!("Software\\Microsoft\\PowerToys");
const VALUE: PCWSTR = w!("SettingsBackupAndRestoreDir");

#[derive(Default)]
pub struct Page {
    /// Read when first shown.
    pub folder: Option<PathBuf>,
    status: Option<(Tone, String)>,
    /// The folder dialog runs on a thread of its own.
    picking: Option<Receiver<PathBuf>>,
    /// The two expanders, closed by the user or opened.
    admin: Option<bool>,
    restore: Option<bool>,
    versions: Option<bool>,
    icons: bool,
    /// A check or a download, on a thread of its own.
    checking: Option<Receiver<update::State>>,
    /// The last answer, read when first shown.
    update: Option<update::State>,
}

impl Page {
    pub fn picked(&mut self) {
        let Some(Ok(dir)) = self.picking.as_ref().map(Receiver::try_recv) else { return };
        self.picking = None;
        let data = sys::wide(&dir.to_string_lossy());
        let saved = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, VALUE, REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32) };
        self.status = saved.ok().err().map(|e| (Tone::Bad, e.to_string()));
        self.folder = Some(dir);
    }
}

fn known_folder() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut size = 2048;
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok();
    found.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)])))
}

fn default_folder() -> PathBuf {
    let documents = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok().map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        })
    };
    PathBuf::from(documents.unwrap_or_default()).join("PowerToys").join("Backup")
}

/// The system's dialog on a thread of its own, for a folder or for a file.
pub(super) fn pick(owner: isize, folder: bool) -> Receiver<PathBuf> {
    let (send, receive) = channel();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let chosen = || -> Result<PathBuf> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let folders = if folder { FOS_PICKFOLDERS } else { Default::default() };
            dialog.SetOptions(dialog.GetOptions()? | folders | FOS_FORCEFILESYSTEM)?;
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

pub(super) fn now_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

const THEMES: [&str; 3] = ["dark", "light", "system"];

/// The appearance chosen in the settings, shared with PowerToys.
pub fn mode_of(general: &Value) -> Mode {
    match general["theme"].as_str() {
        Some(t) if t.eq_ignore_ascii_case("dark") => Mode::Dark,
        Some(t) if t.eq_ignore_ascii_case("light") => Mode::Light,
        _ => Mode::System,
    }
}

impl Settings {
    pub(super) fn general(&mut self, ui: &mut Ui, c: &mut Col) {
        let links = [
            (res("GeneralPage_Documentation.Text").to_string(), super::catalog::docs!("toysrust-utilities").to_string()),
            (res("General_Repository.Text").to_string(), crate::update::PAGE.to_string()),
        ];
        let about = own(res("General.ModuleDescription").lines().next().unwrap_or_default());
        cards::intro(ui, c, Some(""), &format!("{about} {}", super::catalog::news()), &links);
        self.error(ui, c);

        cards::group(ui, c, res("General_VersionAndUpdate.Header"));
        self.updates(ui, c);
        let news = self.data.general["show_whats_new_after_updates"].as_bool().unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E789}'), ..Card::new(res("GeneralPage_ShowWhatsNewAfterUpdates.Content")) };
        if cards::switch_card(ui, id_of(2, "news"), c, what, news, crate::gpo::no_news_after_updates()) {
            self.save_general("show_whats_new_after_updates", json!(!news));
        }
        let button = tr("Take the tour", "Hacer el recorrido");
        let what = Card { art: Art::Glyph('\u{E7BE}'), desc: tr("A minute around ToysRust, with Bricky, the brick in the logo.", "Un minuto por ToysRust, con Bricky, la pieza del logotipo."), control: ui.button_width(button, None), ..Card::new(tr("Tour", "Recorrido")) };
        let at = cards::card(ui, c, &what);
        if ui.button(id_of(2, "tour"), at, button, None, Button::Standard, true) {
            self.start_tour();
            ui.wake_at(ui.now);
        }

        cards::group(ui, c, res("StartupAndPermissions.Header"));
        if let Some((on, set)) = self.startup {
            let desc = tr("Only for your user. PowerToys and ToysRust cannot run together, so turn off its automatic start.", "Solo para tu usuario. PowerToys y ToysRust no pueden funcionar a la vez, así que desactiva su inicio automático.");
            let what = Card { art: Art::Glyph('\u{E7E8}'), desc, ..Card::new(res("GeneralPage_RunAtStartUp.Header")) };
            if cards::switch_card(ui, id_of(2, "startup"), c, what, on, crate::gpo::run_at_startup().is_some()) {
                let r = set(!on);
                self.startup = Some((if r.is_ok() { !on } else { on }, set));
                self.data.done(r);
            }
        }
        self.administrator(ui, c);

        self.quick_access_settings(ui, c);

        cards::group(ui, c, res("Appearance_Behavior.Header"));
        self.language(ui, c);
        self.appearance(ui, c);

        self.own_settings(ui, c);

        cards::group(ui, c, res("General_SettingsBackupAndRestoreTitle.Header"));
        self.backup(ui, c);
        let folder = self.data.store.root.to_string_lossy().into_owned();
        let button = tr("Open folder", "Abrir carpeta");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E8B7}'), desc: &folder, control, ..Card::new(tr("Settings files", "Archivos de ajustes")) });
        if ui.button(id_of(2, "folder"), at, button, None, Button::Standard, true) {
            let path = sys::wide(&folder);
            unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), None, None, SW_SHOWNORMAL) };
        }
    }

    /// The version, "Check for updates" and what it found.
    fn updates(&mut self, ui: &mut Ui, c: &mut Col) {
        let dir = crate::app::log_folder().map_or_else(|| self.data.store.root.with_extension("log.d"), Path::to_path_buf);
        match self.host_page.checking.as_ref().map(Receiver::try_recv) {
            Some(Ok(state)) => (self.host_page.checking, self.host_page.update) = (None, Some(state)),
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.host_page.checking = None,
            Some(Err(_)) => ui.wake_at(ui.now + 200.),
            None => {}
        }
        let state = self.host_page.update.get_or_insert_with(|| update::read(&dir)).clone();
        let busy = self.host_page.checking.is_some();
        let automatic = self.data.general["download_updates_automatically"].as_bool().unwrap_or(true) && !crate::gpo::no_update_downloads();

        let version = format!("ToysRust v{}", env!("CARGO_PKG_VERSION"));
        let found = |title: &str| format!("{title} v{}", state.version);
        let desc = match state.status {
            _ if busy => res("General_CheckingForUpdates.Text").to_string(),
            Status::UpToDate if state.checked == 0 => String::new(),
            Status::UpToDate => res("General_UpToDate.Title").into(),
            Status::Available => found(res("General_UpdateAvailableTitle")),
            Status::Ready => found(res("General_UpdateReadyToInstallTitle")),
            Status::DownloadFailed => found(res("General_FailedToDownloadTheNewVersion.Title")),
            Status::NetworkError => tr("Could not check for updates.", "No se han podido buscar actualizaciones.").into(),
        };
        let button = match state.status {
            Status::Ready => res("General_InstallNow.Content"),
            Status::Available => res("General_DownloadAndInstall.Content"),
            Status::DownloadFailed => res("General_TryAgainToDownloadAndInstall.Content"),
            _ => res("GeneralPage_CheckForUpdates.Content"),
        };
        let control = ui.button_width(button, None);
        let open = self.host_page.versions.unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E895}'), desc: &desc, control, ..Card::new(&version) };
        let (at, now) = cards::expander(ui, id_of(2, "versions"), c, what, open);
        self.host_page.versions = Some(now);
        if ui.button(id_of(2, "update"), at, button, None, Button::Standard, !busy) {
            match state.status {
                Status::Ready => self.install_update(ui, &dir, &state),
                // The button that offers the download does it, whatever the switch says.
                status => self.check_updates(ui, dir.clone(), automatic || matches!(status, Status::Available | Status::DownloadFailed)),
            }
        }
        if now {
            if !state.page.is_empty() && state.status != Status::UpToDate {
                let y = c.y;
                cards::card(ui, c, &Card::new(""));
                cards::web_link(ui, c.x + 58., (y + c.y) / 2., res("ReleaseNotes.Content"), &state.page);
            }
            let title = res("GeneralPage_AutoDownloadAndInstallUpdates.Header");
            let locked = crate::gpo::no_update_downloads();
            if cards::check(ui, id_of(2, "auto-download"), c, title, res("GeneralPage_AutoDownloadAndInstallUpdates.Description"), automatic, !locked) {
                self.save_general("download_updates_automatically", json!(!automatic));
            }
            let toast = self.data.general["show_new_updates_toast_notification"].as_bool().unwrap_or(true);
            if cards::check(ui, id_of(2, "update-toast"), c, res("GeneralPage_ShowNewUpdatesToast.Header"), "", toast, !crate::gpo::no_update_toast()) {
                self.save_general("show_new_updates_toast_notification", json!(!toast));
            }
            cards::close(c);
        }
        self.install_card(ui, c);
    }

    fn check_updates(&mut self, ui: &mut Ui, dir: PathBuf, fetch: bool) {
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // Asked for by hand: a metered connection does not stop it.
            let _ = send.send(update::check(&dir, fetch, false));
            unsafe { CoUninitialize() };
        });
        self.host_page.checking = Some(receive);
        ui.wake_at(ui.now + 200.);
    }

    /// Starts the downloaded program, which closes this one and installs itself.
    fn install_update(&mut self, ui: &mut Ui, dir: &Path, state: &update::State) {
        let started = update::unpack(dir, state).map_err(std::io::Error::other).and_then(|exe| self.start_setup(&exe, true));
        ui.close |= started.is_ok();
        self.data.error = started.err().map(|e| e.to_string());
    }

    /// `quiet` skips the installer's question, for an update.
    fn start_setup(&self, exe: &Path, quiet: bool) -> std::io::Result<()> {
        let mut command = std::process::Command::new(exe);
        command.arg("--install").args(quiet.then_some("--quiet"));
        if !self.host.is_invalid() {
            command.args(["--replace", &(self.host.0 as usize).to_string()]);
        }
        command.spawn().map(drop)
    }

    /// For a copy that runs from anywhere else.
    fn install_card(&mut self, ui: &mut Ui, c: &mut Col) {
        if self.data.private || install::installed() {
            return;
        }
        let title = tr("Install on this computer", "Instalar en este equipo");
        let desc = tr("Copies ToysRust to your user folder and adds it to the Start menu and to Windows' list of apps.", "Copia ToysRust a tu carpeta de usuario y lo añade al menú Inicio y a la lista de aplicaciones de Windows.");
        let button = tr("Install", "Instalar");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E896}'), desc, control, ..Card::new(title) });
        if ui.button(id_of(2, "install"), at, button, None, Button::Standard, true) {
            let started = std::env::current_exe().and_then(|exe| self.start_setup(&exe, false));
            // Its question comes first: the window can go.
            ui.close |= started.is_ok();
            self.data.error = started.err().map(|e| e.to_string());
        }
    }

    fn save_general(&mut self, key: &str, v: Value) {
        let saved = Store::update(&self.data.store.general_path(), |g| g[key] = v);
        self.data.done(saved);
    }

    /// The flyout of the tray icon and the shortcut that shows it.
    fn quick_access_settings(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, res("QuickAccessTitle.Title"));
        let on = self.data.general["enable_quick_access"].as_bool().unwrap_or(true);
        let desc = res("GeneralPage_EnableQuickAccess.Description");
        let what = Card { art: Art::Glyph('\u{E7C4}'), desc, ..Card::new(res("GeneralPage_EnableQuickAccess.Header")) };
        if cards::switch_card(ui, id_of(2, "quick"), c, what, on, false) {
            self.save_general("enable_quick_access", json!(!on));
        }
        let keys = Props(&json!({ "properties": { "keys": self.data.general["quick_access_shortcut"] } })).hotkey("keys", Default::default());
        let control = ui.hotkey_width(keys);
        let what = Card { art: Art::Glyph('\u{E765}'), control, enabled: on, ..Card::new(res("GeneralPage_QuickAccessShortcut.Header")) };
        let at = cards::card(ui, c, &what);
        let data = &self.data;
        if let Some(h) = ui.hotkey(id_of(2, "quick-keys"), at, keys, Default::default(), on, &|h| data.clash(h, usize::MAX, "")) {
            self.save_general("quick_access_shortcut", model::hotkey(h));
        }
        self.quick_access_icons(ui, c);
    }

    /// Which utilities Quick Access shows, and their order.
    fn quick_access_icons(&mut self, ui: &mut Ui, c: &mut Col) {
        let what = Card { art: Art::Glyph('\u{E8FD}'), desc: tr("Choose which ones appear, and in what order.", "Elige cuáles salen y en qué orden."), ..Card::new(tr("Quick access icons", "Iconos del acceso rápido")) };
        self.host_page.icons = cards::expander(ui, id_of(2, "quick-icons"), c, what, self.host_page.icons).1;
        if !self.host_page.icons {
            return;
        }
        let mut all = panel::arranged(&self.data.own);
        // Those that are off do not appear, wherever they are.
        let on: Vec<(usize, usize)> = (0..all.len()).filter_map(|n| Some((n, ALL.iter().position(|m| m.key == all[n].0)?))).filter(|(_, i)| self.data.enabled(*i)).collect();
        if on.is_empty() {
            cards::card(ui, c, &Card::new(res("NoActionsToShow.Text")));
        }
        let mut changed = false;
        for (row, &(n, i)) in on.iter().enumerate() {
            let (key, shown) = all[n];
            let control = cards::switch_width(ui) + 88.;
            let at = cards::card(ui, c, &Card { art: Art::Icon(catalog::entry(i).icon), control, ..Card::new(catalog::name(i)) });
            let arrows = [("up", '\u{E70E}', tr("Move up", "Subir"), row.checked_sub(1)), ("down", '\u{E70D}', tr("Move down", "Bajar"), Some(row + 1).filter(|r| *r < on.len()))];
            for (k, (id, glyph, name, to)) in arrows.into_iter().enumerate() {
                let id = id_of(2, (id, key));
                let label = std::mem::replace(&mut ui.label, (format!("{}: {name}", catalog::name(i)), String::new()));
                if ui.button(id, rect(at.x + k as f32 * 36., at.cy() - 16., 32., 32.), "", Some(glyph), Button::Subtle, to.is_some())
                    && let Some(to) = to
                {
                    all.swap(n, on[to].0);
                    changed = true;
                }
                ui.label = label;
                ui.tip(id, name);
            }
            if cards::switch(ui, id_of(2, ("shown", key)), at, shown, true) {
                all.iter_mut().filter(|q| q.0 == key).for_each(|q| q.1 = !shown);
                changed = true;
            }
        }
        ui.label = Default::default();
        cards::close(c);
        if changed {
            let hidden: Vec<_> = all.iter().filter(|q| !q.1).map(|q| q.0).collect();
            self.data.save_own("quick_access", json!({"order": all.iter().map(|q| q.0).collect::<Vec<_>>(), "hidden": hidden}));
        }
    }

    fn administrator(&mut self, ui: &mut Ui, c: &mut Col) {
        let elevated = sys::elevated();
        let title = if elevated { res("GeneralSettings_RunningAsAdminText") } else { res("GeneralSettings_RunningAsUserText") };
        let desc = tr("Needed to manage windows of programs that run as administrator.", "Necesario para manejar las ventanas de programas que se ejecutan como administrador.");
        let button = own(res("GeneralPage_RestartAsAdmin_Button.Content"));
        let control = if elevated { 0. } else { ui.button_width(button, None) };
        let open = self.host_page.admin.unwrap_or(true);
        let id = id_of(2, "admin");
        let (at, now) = cards::expander(ui, id, c, Card { art: Art::Glyph('\u{E7EF}'), desc, control, ..Card::new(title) }, open);
        self.host_page.admin = Some(now);
        // Only the real instance can be replaced.
        let possible = !self.data.private && !self.host.is_invalid();
        if !elevated && ui.button(id_of(2, "elevate"), at, button, None, Button::Standard, possible) {
            ui.close |= sys::run_as_administrator(&["--replace".into(), (self.host.0 as usize).to_string()]);
        }
        if !now {
            return;
        }
        let title = res("GeneralSettings_AlwaysRunAsAdminText.Header");
        let desc = tr("Windows asks for permission each time ToysRust starts.", "Windows pide permiso cada vez que se inicia ToysRust.");
        let y = c.y;
        let at = cards::card(ui, c, &Card { desc, control: 20., ..Card::new(title) });
        let on = self.data.general["run_elevated"].as_bool().unwrap_or(false);
        if ui.checkbox(id_of(2, "run_elevated"), at.x, (y + c.y) / 2., on, true) {
            let saved = Store::update(&self.data.store.general_path(), |g| g["run_elevated"] = json!(!on));
            self.data.done(saved);
        }
        let y = c.y;
        cards::card(ui, c, &Card::new(""));
        let link = res("GeneralPage_ToggleSwitch_AlwaysRunElevated_Link.Content");
        cards::web_link(ui, c.x + 58., (y + c.y) / 2., link, super::catalog::docs!("running-as-administrator"));
        cards::close(c);
    }

    /// The language of every window, shared with PowerToys through its `language.json`.
    fn language(&mut self, ui: &mut Ui, c: &mut Col) {
        let desc = tr("Of all the windows of ToysRust. PowerToys uses the same choice.", "De todas las ventanas de ToysRust. PowerToys usa la misma elección.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{F2B7}'), desc, control: 240., ..Card::new(res("LanguageHeader.Header")) });
        self.language_box(ui, id_of(2, "language"), at);
    }

    pub(super) fn language_box(&mut self, ui: &mut Ui, id: Id, at: Rect) {
        let root = self.data.store.root.clone();
        let mut names = vec![tr("Windows language", "Idioma de Windows")];
        names.extend(LANGS.iter().map(|l| l.2));
        let chosen = match lang::saved(&root) {
            None => 1,
            Some(t) if t.is_empty() => 0,
            Some(t) => 1 + lang::of_tag(&t) as usize,
        };
        if let Some(n) = ui.dropdown(id, at, &names, Some(chosen), true) {
            let tag = if n == 0 { "" } else { LANGS[n - 1].1 };
            let saved = lang::save(&root, tag);
            if saved.is_ok() {
                lang::set(lang::of_tag(tag));
            }
            self.data.done(saved);
        }
    }

    fn theme_names() -> [&'static str; 3] {
        [res("Radio_Theme_Dark.Content"), res("Radio_Theme_Light.Content"), res("Radio_Theme_Default.Content")]
    }

    pub(super) fn theme_box(&mut self, ui: &mut Ui, id: Id, at: Rect) {
        let names = Self::theme_names();
        let chosen = match mode_of(&self.data.general) {
            Mode::Dark => 0,
            Mode::Light => 1,
            Mode::System => 2,
        };
        if let Some(n) = ui.dropdown(id, at, &names, Some(chosen), true) {
            let saved = Store::update(&self.data.store.general_path(), |g| g["theme"] = json!(THEMES[n]));
            self.data.done(saved);
        }
    }

    fn appearance(&mut self, ui: &mut Ui, c: &mut Col) {
        let y = c.y;
        // The second line is the link to Windows' own page of colors.
        // Wider than usual with a larger text.
        let control = ui.dropdown_width(&Self::theme_names()).max(240.);
        let link = res("Windows_Color_Settings.Content");
        // A link that does not fit beside the list sends it below, as asking for all the width does.
        let room = if ui.measure(link, BODY) > c.w - 58. - 24. - control - 16. { c.w } else { control };
        let mut at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E790}'), desc: " ", control: room, ..Card::new(res("ColorModeHeader.Header")) });
        at.w = at.w.min(control);
        self.theme_box(ui, id_of(2, "theme"), at);
        ui.label = Default::default();
        // On the second line, however tall the card is. In a narrow window the list goes under it.
        let below = if at.x <= c.x + 58. { ROW + 8. } else { 0. };
        cards::web_link(ui, c.x + 58., y + (c.y - 2. - below - y) / 2. + 10., link, "ms-settings:colors");
    }

    fn backup(&mut self, ui: &mut Ui, c: &mut Col) {
        let folder = self.host_page.folder.get_or_insert_with(|| known_folder().unwrap_or_else(default_folder)).clone();
        let labels = [res("General_SettingsBackupAndRestore_ButtonBackup.Content"), res("General_SettingsBackupAndRestore_ButtonRestore.Content")];
        let widths = labels.map(|l| ui.button_width(l, None));
        let desc = tr("Restoring applies the latest backup of the folder.", "Restaurar aplica la última copia de la carpeta.");
        let what = Card { art: Art::Glyph('\u{E777}'), desc, control: widths[0] + widths[1] + 8., ..Card::new(res("General_SettingsBackupAndRestore.Header")) };
        let open = self.host_page.restore.unwrap_or(true);
        let (at, now) = cards::expander(ui, id_of(2, "restore-card"), c, what, open);
        self.host_page.restore = Some(now);
        let root = self.data.store.root.clone();
        if ui.button(id_of(2, "backup"), rect(at.x, at.y, widths[0], at.h), labels[0], None, Button::Standard, true) {
            let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
            self.host_page.status = Some(match backup::back_up(&root, &folder, now_seconds(), &computer) {
                Ok(Done::Yes) => (Tone::Good, res("General_SettingsBackupAndRestore_BackupComplete").into()),
                Ok(Done::Nothing) => (Tone::Info, res("General_SettingsBackupAndRestore_NothingToBackup").into()),
                Ok(Done::Missing) => (Tone::Warn, res("General_SettingsBackupAndRestore_NoSettingsFilesFound").into()),
                Err(e) => (Tone::Bad, e),
            });
        }
        if ui.button(id_of(2, "restore"), rect(at.x + widths[0] + 8., at.y, widths[1], at.h), labels[1], None, Button::Standard, true) {
            self.host_page.status = Some(match backup::restore(&root, &folder) {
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
            if ui.button(id_of(2, "backup-folder"), at, change, None, Button::Standard, !self.data.private) {
                self.host_page.picking = Some(pick(sys::host().0 as isize, true));
            }
            cards::close(c);
        }
        if let Some((tone, text)) = &self.host_page.status {
            c.y += ui.info(c.x, c.y + 2., c.w, *tone, text) + 4.;
        }
    }
}
