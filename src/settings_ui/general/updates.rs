//! The version, looking for a newer one and what happens when it is found.
use super::*;
use crate::{install, update::{self, Status}};
use std::path::Path;

#[derive(Default)]
pub struct State {
    /// The expander, closed by the user or opened.
    versions: Option<bool>,
    /// A check or a download, on a thread of its own.
    checking: Option<Receiver<update::State>>,
    /// The last answer, read when first shown.
    update: Option<update::State>,
}

impl Settings {
    pub(super) fn updates_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.updates(ui, c);
        let news = self.data.general["show_whats_new_after_updates"].as_bool().unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E789}'), ..Card::new(res("GeneralPage_ShowWhatsNewAfterUpdates.Content")) };
        if cards::switch_card(ui, id_of(2, "news"), c, what, news, crate::gpo::no_news_after_updates()) {
            self.save_general("show_whats_new_after_updates", json!(!news));
        }
    }

    /// The version, "Check for updates" and what it found.
    fn updates(&mut self, ui: &mut Ui, c: &mut Col) {
        let dir = crate::app::log_folder().map_or_else(|| self.data.store.root.with_extension("log.d"), Path::to_path_buf);
        match self.host_page.updates.checking.as_ref().map(Receiver::try_recv) {
            Some(Ok(state)) => (self.host_page.updates.checking, self.host_page.updates.update) = (None, Some(state)),
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.host_page.updates.checking = None,
            Some(Err(_)) => ui.wake_at(ui.now + 200.),
            None => {}
        }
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
        self.host_page.updates.checking = Some(receive);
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
}
