//! The version, looking for a newer one and what happens when it is found.
use super::*;
use crate::{install, store, update::{self, Status}};
use std::path::Path;

#[derive(Default)]
pub struct State {
    /// The expander, closed by the user or opened.
    versions: Option<bool>,
    /// A check or a download, on a thread of its own.
    checking: Option<Receiver<update::State>>,
    /// The last answer, read when first shown.
    update: Option<update::State>,
    /// Whether this window has already looked by itself.
    looked: bool,
}

/// Who updates the package.
pub(super) fn by_store() -> &'static str {
    tr("The Microsoft Store keeps it up to date.", "Microsoft Store la mantiene al día.")
}

impl State {
    /// The resident process may have looked again while the window was behind.
    pub fn look_again(&mut self) {
        (self.update, self.looked) = (None, false);
    }
}

impl Settings {
    fn update_folder(&self) -> PathBuf {
        crate::app::log_folder().map_or_else(|| self.data.store.root.with_extension("log.d"), Path::to_path_buf)
    }

    /// Looks for a new version when the window opens, if the last time was not a moment ago. It only asks: the
    /// download is left to the button or to the resident process.
    pub(in crate::settings_ui) fn look_on_open(&mut self, ui: &mut Ui) {
        if self.host_page.updates.looked || self.host_page.updates.checking.is_some() {
            return;
        }
        self.host_page.updates.looked = true;
        if self.data.private || !install::installed() || store::packaged() {
            return;
        }
        let dir = self.update_folder();
        let last = update::read(&dir);
        if update::due_on_open(self.data.own["update_check"].as_str().unwrap_or_default(), last.status, update::now().saturating_sub(last.checked)) {
            self.check_updates(ui, dir, false);
        }
    }

    /// The answer of a check, once it is there.
    pub(in crate::settings_ui) fn hear_updates(&mut self, ui: &mut Ui) {
        match self.host_page.updates.checking.as_ref().map(Receiver::try_recv) {
            Some(Ok(state)) => (self.host_page.updates.checking, self.host_page.updates.update) = (None, Some(state)),
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.host_page.updates.checking = None,
            Some(Err(_)) => ui.wake_at(ui.now + 200.),
            None => {}
        }
    }

    /// The version that waits to be installed, for the button of the home page; not one the user skipped.
    pub(in crate::settings_ui) fn new_version(&mut self) -> Option<String> {
        if store::packaged() {
            return None;
        }
        let dir = self.update_folder();
        let state = self.host_page.updates.update.get_or_insert_with(|| update::read(&dir));
        let found = matches!(state.status, Status::Available | Status::Ready | Status::DownloadFailed) && self.data.own["update_skipped"] != state.version.as_str();
        found.then(|| state.version.clone())
    }

    pub(super) fn updates_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.updates(ui, c);
        let words = ["day", "week", "never"];
        let names = [tr("Every day", "Cada día"), tr("Every week", "Cada semana"), tr("Only when I ask", "Solo cuando yo lo pida")];
        let chosen = words.iter().position(|w| self.data.own["update_check"] == *w).unwrap_or(0);
        let control = ui.dropdown_width(&names);
        let desc = tr("The installed program looks on its own.", "El programa instalado mira por su cuenta.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E787}'), desc, control, ..Card::new(tr("How often to look for a new version", "Cada cuánto buscar una versión nueva")) });
        if let Some(n) = ui.dropdown(id_of(2, "update-check"), at, &names, Some(chosen), true) {
            self.data.save_own("update_check", json!(words[n]));
        }
        let news = self.data.general["show_whats_new_after_updates"].as_bool().unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E789}'), ..Card::new(res("GeneralPage_ShowWhatsNewAfterUpdates.Content")) };
        if cards::switch_card(ui, id_of(2, "news"), c, what, news, crate::gpo::no_news_after_updates()) {
            self.save_general("show_whats_new_after_updates", json!(!news));
        }
    }

    /// The version, "Check for updates" and what it found.
    fn updates(&mut self, ui: &mut Ui, c: &mut Col) {
        if store::packaged() {
            let version = format!("ToysRust v{}", env!("CARGO_PKG_VERSION"));
            if cards::link_card(ui, id_of(2, "versions"), c, &Card { art: Art::Glyph('\u{E895}'), desc: by_store(), ..Card::new(&version) }) {
                cards::open_url(store::PAGE);
            }
            return;
        }
        let dir = self.update_folder();
        let state = self.host_page.updates.update.get_or_insert_with(|| update::read(&dir)).clone();
        let busy = self.host_page.updates.checking.is_some();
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
        let desc = if busy || state.checked == 0 {
            desc
        } else {
            let when = tr("Last checked: {}", "Última comprobación: {}").replace("{}", &date_time(state.checked as i64));
            format!("{desc}\n{when}")
        };
        let button = match state.status {
            Status::Ready => res("General_InstallNow.Content"),
            Status::Available => res("General_DownloadAndInstall.Content"),
            Status::DownloadFailed => res("General_TryAgainToDownloadAndInstall.Content"),
            _ => res("GeneralPage_CheckForUpdates.Content"),
        };
        let control = ui.button_width(button, None);
        let open = self.host_page.updates.versions.unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E895}'), desc: &desc, control, ..Card::new(&version) };
        let (at, now) = cards::expander(ui, id_of(2, "versions"), c, what, open);
        self.host_page.updates.versions = Some(now);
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
            if !state.version.is_empty() {
                self.skip_row(ui, c, &state.version);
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

    /// A newer version that is not to be announced; it is still offered here.
    fn skip_row(&mut self, ui: &mut Ui, c: &mut Col, version: &str) {
        let title = tr("Skip this version", "Saltar esta versión");
        if self.data.own["update_skipped"] == version {
            let desc = tr("It is not announced again; you can still install it here.", "No se vuelve a avisar; puedes instalarla desde aquí.");
            cards::card(ui, c, &Card { desc, ..Card::new(tr("Version skipped", "Versión saltada")) });
            return;
        }
        let desc = tr("No more notices until there is a newer one.", "Sin más avisos hasta que haya una más nueva.");
        let button = tr("Skip version", "Saltar versión");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { desc, control, ..Card::new(title) });
        if ui.button(id_of(2, "skip"), at, button, None, Button::Standard, true) {
            self.data.save_own("update_skipped", json!(version));
        }
    }

    fn check_updates(&mut self, ui: &mut Ui, dir: PathBuf, fetch: bool) {
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // Asked for by hand: a metered connection does not stop it.
            let _ = send.send(update::check(&dir, fetch, false));
            unsafe { CoUninitialize() };
        });
        self.host_page.updates.checking = Some(receive);
        ui.wake_at(ui.now + 200.);
    }

    /// Starts the downloaded program, which closes this one and installs itself.
    fn install_update(&mut self, ui: &mut Ui, dir: &Path, state: &update::State) {
        let started = update::unpack(dir, state).map_err(std::io::Error::other).and_then(|exe| match crate::app::portable() {
            // It stays where it is.
            Some(_) => self.start_as_ours(&install::replace_this(&exe)?),
            None => self.start_setup(&exe, true),
        });
        ui.close |= started.is_ok();
        self.data.error = started.err().map(|e| e.to_string());
    }

    /// Starts that program in the place of the resident one, with its settings open.
    pub(super) fn start_as_ours(&self, exe: &Path) -> std::io::Result<()> {
        let host = (self.host.0 as usize).to_string();
        std::process::Command::new(exe).args(["--replace", &host, "--page", "Home"]).spawn().map(drop)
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
        if self.data.private || install::installed() || store::packaged() {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::{click, start, temp};

    #[test]
    fn the_frequency_and_the_skipped_version_are_saved() {
        let root = temp("updates");
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Updates);
        let found = update::State { status: Status::Available, version: "999.0".into(), checked: 1_700_000_000, ..Default::default() };
        view.host_page.updates.update = Some(found);
        let mut ui = start(&mut view, (1000., 3000.));
        assert_eq!(view.data.own["update_check"], Value::Null);
        click(&mut ui, &mut view, "Skip this version: Skip version");
        assert_eq!(view.data.own["update_skipped"], "999.0");
        // Still offered.
        assert!(ui.nodes.iter().any(|n| n.name.contains(res("General_DownloadAndInstall.Content"))));
        click(&mut ui, &mut view, "How often to look for a new version");
        click(&mut ui, &mut view, "Every week");
        assert_eq!(view.data.own["update_check"], "week");
        std::fs::remove_dir_all(root).unwrap();
    }

    fn with(status: Status, root: &Path) -> Settings {
        let mut view = Settings::new(Data::new(root.to_path_buf(), true), HWND::default());
        view.page = Page::Home;
        view.host_page.updates.update = Some(update::State { status, version: "999.0".into(), checked: 1_700_000_000, ..Default::default() });
        view
    }

    #[test]
    fn the_home_page_says_there_is_a_new_version() {
        let root = temp("update-button");
        let shown = |ui: &Ui| ui.nodes.iter().any(|n| n.name == "Update available");
        for status in [Status::UpToDate, Status::NetworkError] {
            assert!(!shown(&start(&mut with(status, &root), (1200., 800.))));
        }
        for width in [1200., 1000., 620., 420.] {
            let ui = start(&mut with(Status::Ready, &root), (width, 800.));
            let at = ui.nodes.iter().find(|n| n.name == "Update available").unwrap().rect;
            let over = |n: &&crate::ui::Node| matches!(n.role, Role::Button | Role::Link) && n.name != "Update available" && n.rect.x < at.right() && at.x < n.rect.right() && n.rect.y < at.bottom() && at.y < n.rect.bottom();
            assert!(ui.nodes.iter().find(over).is_none() && at.right() <= width, "over another at {width}");
        }
        let mut view = with(Status::Available, &root);
        let mut ui = start(&mut view, (1200., 800.));
        click(&mut ui, &mut view, "Update available");
        assert!(view.page == Page::General(Part::Updates));
        let mut view = with(Status::Ready, &root);
        view.data.save_own("update_skipped", json!("999.0"));
        assert!(!shown(&start(&mut view, (1200., 800.))));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_update_button() {
        let root = temp("capture-update");
        for (name, width) in [("update-wide", 1200.), ("update-middle", 1000.), ("update-narrow", 620.)] {
            let root = root.clone();
            crate::settings_ui::tests::capture::shot(name, (width, 500.), false, move || Box::new(with(Status::Ready, &root)));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
