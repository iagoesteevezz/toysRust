//! What helps to find out why something does not work.
use super::*;
use crate::{lang, modules, shell_menu::{self, Menu}, ui::hotkey::describe, win};
use std::path::Path;
use windows::Win32::{
    Graphics::{Dwm::DWMWA_CLOAKED, Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW}},
    System::{Registry::*, Threading::*},
};

#[derive(Default)]
pub struct State {
    /// The checks and the last lines of the log, looked at when the page is opened.
    pub found: Option<(Vec<Check>, Vec<String>)>,
    copied: bool,
}

pub struct Check {
    ok: bool,
    title: &'static str,
    detail: String,
    repair: Option<Repair>,
}

#[derive(Clone)]
enum Repair {
    Start,
    Startup,
    Elevate,
    Menus(Vec<Menu>),
}

pub(super) fn log_file(data: &Data) -> PathBuf {
    // Where `app::run` puts it, also for the tests, which have none.
    app::log_folder().map_or_else(|| data.store.root.with_extension("log.d"), Path::to_path_buf).join("toysrust.log")
}

fn tail(path: &Path, lines: usize) -> Vec<String> {
    let text = String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].iter().map(|l| l.to_string()).collect()
}

/// Replaces `from` whatever its case; with `word`, only where no letter or digit touches it.
fn replace(text: &str, from: &str, to: &str, word: bool) -> String {
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let (chars, from): (Vec<char>, Vec<char>) = (text.chars().collect(), from.chars().map(lower).collect());
    if from.is_empty() {
        return text.into();
    }
    let (mut out, mut i) = (String::new(), 0);
    while i < chars.len() {
        let end = i + from.len();
        let found = end <= chars.len() && chars[i..end].iter().zip(&from).all(|(c, f)| lower(*c) == *f);
        let alone = || (i == 0 || !chars[i - 1].is_alphanumeric()) && chars.get(end).is_none_or(|c| !c.is_alphanumeric());
        if found && (!word || alone()) {
            out.push_str(to);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Takes the user's name and the computer's out of what is going to be pasted somewhere public.
fn redact(text: &str, profile: &str, user: &str, computer: &str) -> String {
    let mut out = text.to_string();
    // As Windows writes it, with the other slash and escaped, as in JSON.
    for path in [profile.to_string(), profile.replace('\\', "/"), profile.replace('\\', "\\\\")] {
        out = replace(&out, &path, "%USERPROFILE%", false);
    }
    out = replace(&out, computer, "%COMPUTERNAME%", true);
    replace(&out, user, "%USERNAME%", true)
}

fn registry_text(name: PCWSTR) -> String {
    let mut buf = [0u16; 64];
    let mut size = 128;
    let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let found = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok();
    if found { String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]) } else { String::new() }
}

fn revision() -> u32 {
    let (mut v, mut size) = (0u32, 4);
    let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, w!("UBR"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut size)) };
    v
}

fn monitors() -> Vec<String> {
    sys::Monitor::all().iter().map(|m| {
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let _ = unsafe { EnumDisplaySettingsW(PCWSTR(m.device.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) };
        let a = m.area;
        let primary = if m.primary { ", primary" } else { "" };
        format!("{}×{}, {:.0} %, {} Hz{primary}", a.right - a.left, a.bottom - a.top, m.scale * 100., mode.dmDisplayFrequency)
    }).collect()
}

/// A window of a program that runs as administrator, if we do not: its file's name.
fn elevated_program() -> Option<String> {
    let own = unsafe { GetCurrentProcessId() };
    win::visible_windows().into_iter().find_map(|w| {
        let pid = win::thread_and_process(w).1;
        let app = pid != own && !sys::window_text(w).is_empty() && !win::ex_style(w).contains(WS_EX_TOOLWINDOW) && win::dwm::<u32>(w, DWMWA_CLOAKED).unwrap_or(0) == 0;
        (app && win::out_of_reach(w)).then(|| {
            let path = sys::process_path(w);
            path.rsplit('\\').next().filter(|n| !n.is_empty()).map_or_else(|| sys::window_text(w), String::from)
        })
    })
}

const MENUS: [(Menu, &str); 5] = [(Menu::Rename, "PowerRename"), (Menu::Resize, "Image Resizer"), (Menu::Locksmith, "File Locksmith"), (Menu::NewPlus, "NewPlus"), (Menu::Registry, "RegistryPreview")];

impl Settings {
    fn running(&self) -> bool {
        !self.host.is_invalid() && unsafe { IsWindow(Some(self.host)) }.as_bool()
    }

    /// Whether the resident process runs as administrator; this window, started by it, if it cannot be asked.
    fn resident_elevated(&self) -> bool {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(self.host, Some(&mut pid)) };
        let asked = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().and_then(|p| {
            let elevated = win::elevated_process(p);
            let _ = unsafe { CloseHandle(p) };
            elevated
        });
        asked.unwrap_or_else(sys::elevated)
    }

    fn checks(&self) -> Vec<Check> {
        let private = self.data.private;
        let running = self.running();
        let mut out = vec![Check {
            ok: running,
            title: tr("ToysRust in the background", "ToysRust en segundo plano"),
            detail: if running { tr("It is running.", "Está en marcha.") } else { tr("It is not running: shortcuts and utilities do not work.", "No está en marcha: los atajos y las utilidades no funcionan.") }.into(),
            repair: (!running && !private).then_some(Repair::Start),
        }];
        let other = !modules::processes("PowerToys.exe").is_empty();
        out.push(Check {
            ok: !other,
            title: tr("PowerToys at the same time", "PowerToys a la vez"),
            detail: if other { tr("PowerToys is also running and both answer to the same things. Exit it from its tray icon.", "PowerToys también está en marcha y los dos responden a lo mismo. Ciérralo desde su icono de la bandeja.") } else { tr("PowerToys is not running.", "PowerToys no está en marcha.") }.into(),
            repair: None,
        });
        // A private instance never starts with Windows nor writes the registry.
        if self.startup.is_some() && !private {
            let (on, elsewhere) = (self.startup.is_some_and(|s| s.0), autostart::elsewhere());
            out.push(Check {
                ok: !elsewhere,
                title: tr("Start with Windows", "Iniciar con Windows"),
                detail: match (on, elsewhere) {
                    (_, true) => tr("Windows starts another copy of ToysRust, not this one.", "Windows inicia otra copia de ToysRust, no esta."),
                    (true, _) => tr("Windows starts this copy.", "Windows inicia esta copia."),
                    _ => tr("It is turned off.", "Está desactivado."),
                }.into(),
                repair: elsewhere.then_some(Repair::Startup),
            });
        }
        let blocked = (!self.resident_elevated()).then(elevated_program).flatten();
        out.push(Check {
            ok: blocked.is_none(),
            title: tr("Shortcuts in every program", "Atajos en todos los programas"),
            detail: match &blocked {
                Some(name) => tr("{} runs as administrator and ToysRust does not: while it is in front, the shortcuts do not reach it.", "{} se ejecuta como administrador y ToysRust no: mientras esté delante, los atajos no le llegan.").replace("{}", name),
                None => tr("No open program keeps them out.", "Ningún programa abierto los bloquea.").into(),
            },
            repair: (blocked.is_some() && running && !private).then_some(Repair::Elevate),
        });
        if !private {
            let on = |key: &str| ALL.iter().position(|m| m.key == key).is_some_and(|i| self.data.enabled(i));
            let missing: Vec<(Menu, &str)> = MENUS.into_iter().filter(|(menu, key)| on(key) && !shell_menu::registered(*menu)).collect();
            let names: Vec<&str> = missing.iter().filter_map(|m| ALL.iter().position(|a| a.key == m.1).map(catalog::name)).collect();
            out.push(Check {
                ok: missing.is_empty(),
                title: tr("Right-click menus", "Menús del clic derecho"),
                detail: if missing.is_empty() { tr("Those of the utilities that are on are there.", "Están los de las utilidades activadas.").into() } else { format!("{} {}", tr("Missing:", "Faltan:"), names.join(", ")) },
                repair: (!missing.is_empty()).then(|| Repair::Menus(missing.iter().map(|m| m.0).collect())),
            });
        }
        out
    }

    /// Returns whether this window has to close, as the process it belongs to is being replaced.
    fn restart(&mut self, elevate: bool) -> bool {
        let args = ["--replace".to_string(), (self.host.0 as usize).to_string()];
        if elevate || self.data.general["run_elevated"] == true && !sys::elevated() {
            return sys::run_as_administrator(&args);
        }
        let started = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).spawn().map(drop));
        let ok = started.is_ok();
        self.data.done(started);
        ok
    }

    fn repair(&mut self, ui: &mut Ui, what: Repair) {
        match what {
            Repair::Start => {
                let started = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(app::BACKGROUND).spawn().map(drop));
                self.data.done(started);
            }
            Repair::Startup => {
                if let Some((on, set)) = self.startup {
                    let r = set(true);
                    self.startup = Some((r.is_ok() || on, set));
                    self.data.done(r);
                }
            }
            Repair::Elevate => ui.close |= self.restart(true),
            Repair::Menus(menus) => {
                let r = crate::store::lasting_exe().and_then(|exe| menus.into_iter().try_for_each(|m| shell_menu::install(m, &shell_menu::keys(m, &self.data.store.root, &exe))));
                self.data.done(r);
            }
        }
        self.host_page.diagnostics.found = None;
    }

    /// What to paste in a bug report, without the names of the user and the computer. In English, for whoever reads it.
    fn report(&self) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let build = registry_text(w!("CurrentBuildNumber"));
        let language = lang::saved(&self.data.store.root).map_or("default".into(), |t| if t.is_empty() { "Windows".into() } else { t });
        let theme = match mode_of(&self.data.general) {
            Mode::Dark => "dark",
            Mode::Light => "light",
            Mode::System => "as Windows",
        };
        let on: Vec<&str> = ALL.iter().enumerate().filter(|(i, _)| self.data.enabled(*i)).map(|(_, m)| m.title).collect();
        let conflicts: Vec<String> = self.conflicts().into_iter().map(|(h, who)| format!("{}: {who}", describe(h))).collect();
        let mut text = format!(
            "ToysRust {} ({})\nWindows build {build}.{}\nLanguage: {language}\nTheme: {theme}\nAdministrator: {}\nMonitors:\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH,
            revision(),
            yes(self.resident_elevated()),
        );
        monitors().iter().for_each(|m| text.push_str(&format!("  {m}\n")));
        text.push_str(&format!("Utilities on: {}\n", on.join(", ")));
        text.push_str(&format!("Shortcut conflicts: {}\n", if conflicts.is_empty() { "none".into() } else { conflicts.join("; ") }));
        text.push_str("Log:\n");
        tail(&log_file(&self.data), 20).iter().for_each(|l| text.push_str(&format!("  {l}\n")));
        let var = |name| std::env::var(name).unwrap_or_default();
        redact(&text, &var("USERPROFILE"), &var("USERNAME"), &var("COMPUTERNAME"))
    }

    pub(super) fn diagnostics_page(&mut self, ui: &mut Ui, c: &mut Col) {
        if self.host_page.diagnostics.found.is_none() {
            self.host_page.diagnostics.found = Some((self.checks(), tail(&log_file(&self.data), 10)));
        }
        cards::group(ui, c, tr("Report a problem", "Informar de un problema"));
        let button = tr("Copy report", "Copiar informe");
        let desc = tr("Version, Windows, monitors, utilities on and the end of the log, without your name or the computer's.", "Versión, Windows, pantallas, utilidades activadas y el final del registro, sin tu nombre ni el del equipo.");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E8C8}'), desc, control, ..Card::new(tr("Report for an issue", "Informe para una incidencia")) });
        if ui.button(id_of(2, "report"), at, button, None, Button::Standard, true) {
            let report = self.report();
            ui.copy(&report);
            self.host_page.diagnostics.copied = true;
        }
        if self.host_page.diagnostics.copied {
            ui.label = Default::default();
            c.y += ui.info(c.x, c.y, c.w, Tone::Good, tr("Copied. Paste it where you describe the problem.", "Copiado. Pégalo donde cuentes el problema.")) + 2.;
        }
        let possible = !self.data.private && self.running();
        let button = tr("Restart", "Reiniciar");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E72C}'), desc: tr("Closes it and starts it again. This window closes.", "Lo cierra y lo vuelve a abrir. Esta ventana se cierra."), control, ..Card::new(tr("Restart ToysRust", "Reiniciar ToysRust")) });
        ui.label = (tr("Restart ToysRust", "Reiniciar ToysRust").into(), String::new());
        if ui.button(id_of(2, "restart"), at, button, None, Button::Standard, possible) {
            ui.close |= self.restart(false);
        }

        cards::group(ui, c, tr("Checks", "Comprobaciones"));
        let mut repair = None;
        let found = self.host_page.diagnostics.found.take();
        let (checks, lines) = found.unwrap_or_default();
        for (n, check) in checks.iter().enumerate() {
            let fix = tr("Repair", "Reparar");
            let control = if check.repair.is_some() { ui.button_width(fix, None) + 36. } else { 24. };
            let at = cards::card(ui, c, &Card { desc: &check.detail, control, ..Card::new(check.title) });
            let (glyph, color) = if check.ok { ('\u{E73E}', Argb::rgb(0x3FB950)) } else { ('\u{E7BA}', Argb::rgb(0xE3A21A)) };
            ui.icon(glyph, 16., at.right() - 12., at.cy(), color);
            if let Some(what) = &check.repair {
                ui.label = (format!("{fix}: {}", check.title), check.detail.clone());
                if ui.button(id_of(2, ("repair", n)), rect(at.x, at.y, at.w - 36., at.h), fix, None, Button::Standard, true) {
                    repair = Some(what.clone());
                }
            }
        }
        ui.label = Default::default();
        let again = tr("Check again", "Comprobar de nuevo");
        let r = rect(c.x, c.y + 6., ui.button_width(again, Some('\u{E72C}')), ROW);
        let again = ui.button(id_of(2, "check-again"), r, again, Some('\u{E72C}'), Button::Standard, true);
        c.y = r.bottom() + 2.;

        cards::group(ui, c, tr("Last errors", "Últimos errores"));
        let text = if lines.is_empty() { tr("The log is empty.", "El registro está vacío.").to_string() } else { lines.join("\n") };
        ui.label = Default::default();
        let height = ui.paragraph_height(&text, CAPTION, c.w - 32.);
        let r = cards::panel(ui, c, height + 24.);
        ui.paragraph(&text, CAPTION, r.x + 16., r.y + 12., r.w - 32., ui.th.ink2);
        let names = [tr("Open log folder", "Abrir carpeta del registro"), tr("Clear log", "Borrar registro")];
        let widths = names.map(|n| ui.button_width(n, None));
        let open = rect(c.x, c.y + 4., widths[0], ROW);
        // Under it when both do not fit.
        let clear = if widths[0] + widths[1] + 8. > c.w { rect(c.x, open.bottom() + 4., widths[1], ROW) } else { rect(open.right() + 8., open.y, widths[1], ROW) };
        if ui.button(id_of(2, "log-folder"), open, names[0], None, Button::Standard, true)
            && let Some(folder) = log_file(&self.data).parent()
        {
            cards::open_url(&folder.to_string_lossy());
        }
        let clear_log = ui.button(id_of(2, "log-clear"), clear, names[1], None, Button::Standard, !lines.is_empty());
        c.y = clear.bottom() + 2.;

        self.host_page.diagnostics.found = Some((checks, lines));
        if clear_log {
            let r = super::privacy::empty_log(&log_file(&self.data));
            self.data.done(r);
        }
        if again || clear_log {
            self.host_page.diagnostics.found = None;
            ui.wake_at(ui.now);
        }
        if let Some(what) = repair {
            self.repair(ui, what);
            ui.wake_at(ui.now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{click, start, temp};
    use super::*;

    #[test]
    fn nothing_personal_is_left_in_a_report() {
        let text = r"C:\Users\Ana Ruiz\a.txt c:/users/ana ruiz/b C:\\Users\\Ana Ruiz\\c host DEN-PC (den-pc), Ana Ruiz; DEN-PCX stays";
        let out = redact(text, r"C:\Users\Ana Ruiz", "Ana Ruiz", "den-pc");
        assert_eq!(out, r"%USERPROFILE%\a.txt %USERPROFILE%/b %USERPROFILE%\\c host %COMPUTERNAME% (%COMPUTERNAME%), %USERNAME%; DEN-PCX stays");
        assert_eq!(redact("nothing", "", "", ""), "nothing");
    }

    #[test]
    fn the_report_is_copied_and_the_log_cleared() {
        let root = temp("diagnostics");
        let log = root.with_extension("log.d").join("toysrust.log");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        std::fs::write(&log, (0..30).map(|n| format!("line {n}\n")).collect::<String>()).unwrap();
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Diagnostics);
        let mut ui = start(&mut view, (1000., 4000.));
        click(&mut ui, &mut view, &format!("{}: {}", tr("Report for an issue", "Informe para una incidencia"), tr("Copy report", "Copiar informe")));
        let Clipboard::Local(report) = &ui.clipboard else { panic!("the test's own clipboard") };
        assert!(report.starts_with(concat!("ToysRust ", env!("CARGO_PKG_VERSION"))) && report.contains("Monitors:"), "{report}");
        assert!(report.contains("line 10") && !report.contains("line 9\n"), "the last twenty lines");
        click(&mut ui, &mut view, tr("Clear log", "Borrar registro"));
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "");
        std::fs::remove_dir_all(log.parent().unwrap()).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
