//! Copies of the settings, and the folder they are in.
use super::*;
use crate::backup::{self, Done};
use windows::Win32::{System::{Com::CoTaskMemFree, Registry::*}, UI::Shell::*};

/// Where PowerToys remembers the folder of its backups.
const KEY: PCWSTR = w!("Software\\Microsoft\\PowerToys");
const VALUE: PCWSTR = w!("SettingsBackupAndRestoreDir");

#[derive(Default)]
pub struct State {
    /// Read when first shown.
    pub folder: Option<PathBuf>,
    status: Option<(Tone, String)>,
    /// The folder dialog runs on a thread of its own.
    picking: Option<Receiver<PathBuf>>,
    /// The expander, closed by the user or opened.
    restore: Option<bool>,
}

impl State {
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

impl Settings {
    pub(super) fn backup_page(&mut self, ui: &mut Ui, c: &mut Col) {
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

    fn backup(&mut self, ui: &mut Ui, c: &mut Col) {
        let folder = self.host_page.backup.folder.get_or_insert_with(|| known_folder().unwrap_or_else(default_folder)).clone();
        let labels = [res("General_SettingsBackupAndRestore_ButtonBackup.Content"), res("General_SettingsBackupAndRestore_ButtonRestore.Content")];
        let widths = labels.map(|l| ui.button_width(l, None));
        let desc = tr("Restoring applies the latest backup of the folder.", "Restaurar aplica la última copia de la carpeta.");
        let what = Card { art: Art::Glyph('\u{E777}'), desc, control: widths[0] + widths[1] + 8., ..Card::new(res("General_SettingsBackupAndRestore.Header")) };
        let open = self.host_page.backup.restore.unwrap_or(true);
        let (at, now) = cards::expander(ui, id_of(2, "restore-card"), c, what, open);
        self.host_page.backup.restore = Some(now);
        let root = self.data.store.root.clone();
        if ui.button(id_of(2, "backup"), rect(at.x, at.y, widths[0], at.h), labels[0], None, Button::Standard, true) {
            let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
            self.host_page.backup.status = Some(match backup::back_up(&root, &folder, now_seconds(), &computer) {
                Ok(Done::Yes) => (Tone::Good, res("General_SettingsBackupAndRestore_BackupComplete").into()),
                Ok(Done::Nothing) => (Tone::Info, res("General_SettingsBackupAndRestore_NothingToBackup").into()),
                Ok(Done::Missing) => (Tone::Warn, res("General_SettingsBackupAndRestore_NoSettingsFilesFound").into()),
                Err(e) => (Tone::Bad, e),
            });
        }
        if ui.button(id_of(2, "restore"), rect(at.x + widths[0] + 8., at.y, widths[1], at.h), labels[1], None, Button::Standard, true) {
            self.host_page.backup.status = Some(match backup::restore(&root, &folder) {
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
                self.host_page.backup.picking = Some(pick(sys::host().0 as isize, true));
            }
            cards::close(c);
        }
        if let Some((tone, text)) = &self.host_page.backup.status {
            c.y += ui.info(c.x, c.y + 2., c.w, *tone, text) + 4.;
        }
    }
}
