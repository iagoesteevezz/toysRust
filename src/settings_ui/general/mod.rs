//! The pages under General: what is about ToysRust itself and not about one utility. PowerToys has a single
//! `GeneralPage.xaml`; its sections are spread over them.
mod about;
mod backup;
mod changed;
mod diagnostics;
mod glass;
mod keys;
mod look;
mod notices;
mod privacy;
mod quick;
mod start;
mod updates;

use super::{cards::{Art, Card, Col}, catalog::own, *};
use crate::{lang::{self, LANGS}, prefs, ui::widgets::Kind as Button};
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::{System::Com::*, UI::Shell::*};

/// The pages, in the order of the navigation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Start,
    Look,
    Glass,
    Quick,
    Keys,
    Notices,
    Updates,
    Backup,
    Changed,
    Performance,
    Privacy,
    Diagnostics,
    About,
}

impl Part {
    pub const ALL: [Self; 13] = [Self::Start, Self::Look, Self::Glass, Self::Quick, Self::Keys, Self::Notices, Self::Updates, Self::Backup, Self::Changed, Self::Performance, Self::Privacy, Self::Diagnostics, Self::About];

    /// The word it is saved as and asked for with `--page`. The first is the one PowerToys has.
    pub fn word(self) -> &'static str {
        match self {
            Self::Start => "General",
            Self::Look => "Appearance",
            Self::Glass => "Transparency",
            Self::Quick => "QuickAccess",
            Self::Keys => "Shortcuts",
            Self::Notices => "Notifications",
            Self::Updates => "Updates",
            Self::Backup => "Backup",
            Self::Changed => "ChangedSettings",
            Self::Performance => "Performance",
            Self::Privacy => "Privacy",
            Self::Diagnostics => "Diagnostics",
            Self::About => "About",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Self::Start => '\u{E7E8}',
            Self::Look => '\u{E790}',
            Self::Glass => '\u{E7B5}',
            Self::Quick => '\u{E7C4}',
            Self::Keys => '\u{E765}',
            Self::Notices => '\u{EA8F}',
            Self::Updates => '\u{E895}',
            Self::Backup => '\u{E777}',
            Self::Changed => '\u{E70F}',
            Self::Performance => '\u{E9D9}',
            Self::Privacy => '\u{E72E}',
            Self::Diagnostics => '\u{E9D2}',
            Self::About => '\u{E946}',
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Start => tr("Startup and language", "Inicio e idioma"),
            Self::Look => tr("Appearance", "Aspecto"),
            Self::Glass => tr("Transparency", "Transparencia"),
            Self::Quick => tr("Quick Access and icon", "Acceso rápido e icono"),
            Self::Keys => tr("Shortcuts", "Atajos"),
            Self::Notices => tr("Notifications", "Notificaciones"),
            Self::Updates => tr("Updates", "Actualizaciones"),
            Self::Backup => tr("Backup and restore", "Copia de seguridad"),
            Self::Changed => tr("Changed settings", "Ajustes cambiados"),
            Self::Performance => tr("Performance", "Rendimiento"),
            Self::Privacy => tr("Privacy", "Privacidad"),
            Self::Diagnostics => tr("Diagnostics", "Diagnóstico"),
            Self::About => tr("About and help", "Acerca de y ayuda"),
        }
    }

    /// The line under the title.
    fn about(self) -> &'static str {
        match self {
            Self::Start => tr("When ToysRust starts, with which permissions and in which language.", "Cuándo se inicia ToysRust, con qué permisos y en qué idioma."),
            Self::Look => tr("Colors, sizes and movement of ToysRust's windows.", "Colores, tamaños y movimiento de las ventanas de ToysRust."),
            Self::Glass => tr("What is seen behind the windows and the pop-up panels.", "Lo que se ve detrás de las ventanas y de los paneles emergentes."),
            Self::Quick => tr("The icon next to the clock and the panel it opens.", "El icono junto al reloj y el panel que abre."),
            Self::Keys => tr("The shortcuts of every utility, together.", "Los atajos de todas las utilidades, juntos."),
            Self::Notices => tr("What ToysRust tells you, and when.", "Lo que te avisa ToysRust y cuándo."),
            Self::Updates => tr("The version you have and how the next ones arrive.", "La versión que tienes y cómo llegan las siguientes."),
            Self::Backup => tr("Keep your settings, move them to another computer or start again.", "Guarda tus ajustes, llévalos a otro equipo o empieza de cero."),
            Self::Changed => tr("What you have set differently from how it came.", "Lo que tienes distinto de como venía."),
            Self::Performance => tr("What the resident part of ToysRust is using right now.", "Lo que está usando ahora mismo la parte residente de ToysRust."),
            Self::Privacy => tr("What ToysRust keeps on this computer and when it uses the network.", "Lo que ToysRust guarda en este equipo y cuándo usa la red."),
            Self::Diagnostics => tr("For when something does not work as it should.", "Para cuando algo no funciona como debería."),
            Self::About => "",
        }
    }

    /// The settings of the page, for the search box.
    pub fn settings(self) -> Vec<&'static str> {
        match self {
            Self::Start => vec![res("GeneralPage_RunAtStartUp.Header"), res("GeneralSettings_AlwaysRunAsAdminText.Header"), res("LanguageHeader.Header"), tr("Windows startup apps", "Aplicaciones de inicio de Windows"), tr("When this window opens", "Al abrir esta ventana")],
            Self::Look => vec![res("ColorModeHeader.Header"), tr("Black background in the dark theme", "Fondo negro en el tema oscuro"), tr("Accent color", "Color de énfasis"), tr("Custom color", "Color personalizado"), tr("Text size", "Tamaño del texto"), tr("Compact view", "Vista compacta"), tr("Wide scrollbars", "Barras de desplazamiento anchas"), tr("Animations", "Animaciones")],
            Self::Glass => vec![tr("Ready-made looks", "Estilos preparados"), tr("Window material", "Material de las ventanas"), tr("Flyouts and pop-ups material", "Material de los paneles emergentes"), tr("Solid when maximized", "Sólido al maximizar")],
            Self::Quick => vec![res("ShowSystemTrayIcon.Header"), tr("Click on the icon", "Clic en el icono"), tr("Double click on the icon", "Doble clic en el icono"), tr("Middle click on the icon", "Clic central en el icono"), res("GeneralPage_EnableQuickAccess.Header"), res("GeneralPage_QuickAccessShortcut.Header"), tr("Columns", "Columnas"), tr("Quick access icons", "Iconos del acceso rápido")],
            Self::Notices => vec![tr("Notification sound", "Sonido de las notificaciones"), tr("Not in full screen", "No en pantalla completa"), res("GeneralPage_ShowNewUpdatesToast.Header"), tr("Show a test notification", "Mostrar una notificación de prueba"), tr("Time on the screen", "Tiempo en pantalla")],
            Self::Updates => vec![res("General_VersionAndUpdate.Header"), tr("How often to look for a new version", "Cada cuánto buscar una versión nueva"), tr("Skip this version", "Saltar esta versión"), res("GeneralPage_AutoDownloadAndInstallUpdates.Header"), res("GeneralPage_ShowWhatsNewAfterUpdates.Content")],
            Self::Backup => vec![res("General_SettingsBackupAndRestore.Header"), tr("Automatic copies", "Copias automáticas"), tr("Saved copies", "Copias guardadas"), tr("Export settings", "Exportar ajustes"), tr("Import settings", "Importar ajustes"), tr("Settings files", "Archivos de ajustes"), tr("Start again", "Empezar de cero")],
            Self::About => vec![tr("Version", "Versión"), tr("Star on GitHub", "Dar una estrella en GitHub"), tr("Report a bug", "Informar de un error"), tr("Suggest something", "Proponer algo"), res("GeneralPage_Documentation.Text"), tr("Tour", "Recorrido"), tr("Welcome window", "Ventana de bienvenida"), tr("Release notes", "Notas de las versiones"), tr("Website", "Página web"), "Buy me a coffee", "GitHub Sponsors", tr("Licences", "Licencias")],
            Self::Keys | Self::Changed | Self::Performance | Self::Privacy | Self::Diagnostics => vec![],
            Self::Keys => vec![tr("Not while a full-screen program is in front", "No con un programa a pantalla completa delante"), tr("Not in these programs", "No en estos programas")],
            Self::Changed | Self::Performance | Self::Privacy | Self::Diagnostics => vec![],
            Self::Performance => vec![tr("Other ToysRust processes", "Otros procesos de ToysRust")],
            Self::Privacy => vec![tr("What uses the network", "Qué usa la red"), tr("What is kept on this computer", "Qué se guarda en este equipo"), tr("What can see your keys and mouse", "Qué puede ver tu teclado y tu ratón")],
            Self::Diagnostics => vec![tr("Report for an issue", "Informe para una incidencia"), tr("Restart ToysRust", "Reiniciar ToysRust"), tr("Checks", "Comprobaciones"), tr("Last errors", "Últimos errores")],
            Self::Keys | Self::Changed => vec![],
        }
    }
}

/// What the pages remember while the window is open.
#[derive(Default)]
pub struct State {
    pub start: start::State,
    pub quick: quick::State,
    pub keys: keys::State,
    pub updates: updates::State,
    pub backup: backup::State,
    pub changed: changed::State,
    pub privacy: privacy::State,
    pub diagnostics: diagnostics::State,
}

/// A switch of ours: (option, default, icon, title, description).
type Switch<'a> = (&'static str, bool, char, &'a str, &'a str);

/// The system's dialog on a thread of its own, for a folder or for a file.
pub(in crate::settings_ui) fn pick(owner: isize, folder: bool) -> Receiver<PathBuf> {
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

pub(in crate::settings_ui) use start::opening;

pub(in crate::settings_ui) fn now_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A moment as the date and time of this computer, in the language of the window.
pub(in crate::settings_ui) fn date_time(unix: i64) -> String {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let ticks = (unix.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let (mut utc, mut t) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let _ = unsafe { FileTimeToSystemTime(&time, &mut utc).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &utc, &mut t)) };
    let day = super::oobe::date((t.wYear, t.wMonth, t.wDay), windows::Win32::Globalization::DATE_SHORTDATE);
    format!("{day} {:02}:{:02}", t.wHour, t.wMinute)
}

/// The appearance chosen in the settings, shared with PowerToys.
pub fn mode_of(general: &Value) -> Mode {
    match general["theme"].as_str() {
        Some(t) if t.eq_ignore_ascii_case("dark") => Mode::Dark,
        Some(t) if t.eq_ignore_ascii_case("light") => Mode::Light,
        _ => Mode::System,
    }
}

impl Settings {
    pub(super) fn general(&mut self, ui: &mut Ui, c: &mut Col, part: Part) {
        if part != Part::About {
            cards::intro(ui, c, None, part.about(), &[]);
        }
        self.error(ui, c);
        match part {
            Part::Start => self.start_page(ui, c),
            Part::Look => self.look_page(ui, c),
            Part::Glass => self.glass_page(ui, c),
            Part::Quick => self.quick_page(ui, c),
            Part::Keys => self.keys_page(ui, c),
            Part::Notices => self.notices_page(ui, c),
            Part::Updates => self.updates_page(ui, c),
            Part::Backup => self.backup_page(ui, c),
            Part::Changed => self.changed_page(ui, c),
            Part::Performance => c.y = self.monitor.page(ui, self.host, c.x, c.y, c.w),
            Part::Privacy => self.privacy_page(ui, c),
            Part::Diagnostics => self.diagnostics_page(ui, c),
            Part::About => self.about_page(ui, c),
        }
    }

    fn save_general(&mut self, key: &str, v: Value) {
        let saved = Store::update(&self.data.store.general_path(), |g| g[key] = v);
        self.data.done(saved);
    }

    /// Switches saved in ToysRust's own file.
    fn own_switches(&mut self, ui: &mut Ui, c: &mut Col, switches: &[Switch]) {
        for &(key, default, glyph, title, desc) in switches {
            let on = prefs::flag(&self.data.own, key, default);
            // Nothing to sound without them.
            let enabled = !["notification_sound", "quiet_full_screen"].contains(&key) || prefs::flag(&self.data.own, "notifications", true);
            if cards::switch_card(ui, id_of(4, key), c, Card { art: Art::Glyph(glyph), desc, enabled, ..Card::new(title) }, on, false) {
                self.data.save_own(key, json!(!on));
            }
        }
    }
}
