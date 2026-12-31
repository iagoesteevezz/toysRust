//! What this is, where to ask and how to help.
use super::*;
use crate::update::PAGE;
use windows::Win32::System::Registry::*;

const ARCH: &str = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
const WEBSITE: &str = "https://toysrust.iagoestevez.com/";
const COFFEE: &str = "https://buymeacoffee.com/iagoestevez";
const SPONSORS: &str = "https://github.com/sponsors/iagoesteevezz";
/// The sign of what opens in the browser.
const OUTSIDE: char = '\u{E8A7}';

/// Such as `10.0.26100.1234`; nothing about the computer or its user.
fn windows_build() -> String {
    const KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let (mut build, mut size) = ([0u16; 32], 64);
    let found = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, KEY, w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(build.as_mut_ptr().cast()), Some(&mut size)) }.is_ok();
    let build = if found { String::from_utf16_lossy(&build[..(size as usize / 2).saturating_sub(1)]) } else { "?".into() };
    let (mut patch, mut size) = (0u32, 4);
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, KEY, w!("UBR"), RRF_RT_REG_DWORD, None, Some((&mut patch as *mut u32).cast()), Some(&mut size)) };
    format!("10.0.{build}.{patch}")
}

/// The bug form with the version and the system already written (the ids of `.github/ISSUE_TEMPLATE/1-bug.yml`).
fn bug_report(build: &str) -> String {
    format!("{PAGE}/issues/new?template=1-bug.yml&version={}&more=Windows%20{build}%20({ARCH})", env!("CARGO_PKG_VERSION"))
}

/// A card that opens a page in the browser.
fn outside(ui: &mut Ui, c: &mut Col, glyph: char, title: &str, desc: &str, url: &str) {
    if cards::action_card(ui, ui.id(("about", url)), c, &Card { art: Art::Glyph(glyph), desc, ..Card::new(title) }, OUTSIDE) {
        cards::open_url(url);
    }
}

impl Settings {
    pub(super) fn about_page(&mut self, ui: &mut Ui, c: &mut Col) {
        let about = own(res("General.ModuleDescription").lines().next().unwrap_or_default());
        cards::intro(ui, c, Some(""), &format!("{about} {}", super::catalog::news()), &[]);
        self.version_card(ui, c);

        cards::group(ui, c, "GitHub");
        outside(ui, c, '\u{E734}', tr("Star on GitHub", "Dar una estrella en GitHub"), tr("It helps others find ToysRust.", "Ayuda a que otros encuentren ToysRust."), PAGE);
        outside(ui, c, '\u{EBE8}', tr("Report a bug", "Informar de un error"), tr("The form opens with your version and Windows build written.", "El formulario se abre con tu versión y la compilación de Windows ya escritas."), &bug_report(&windows_build()));
        outside(ui, c, '\u{EA80}', tr("Suggest something", "Proponer algo"), tr("A new option, a new utility or a better way.", "Una opción nueva, una utilidad nueva o una forma mejor."), &format!("{PAGE}/issues/new?template=2-idea.yml"));

        cards::group(ui, c, tr("Help", "Ayuda"));
        outside(ui, c, '\u{E8A5}', res("GeneralPage_Documentation.Text"), tr("What each utility does and its shortcut.", "Qué hace cada utilidad y su atajo."), super::catalog::docs!("toysrust-utilities"));
        let button = tr("Take the tour", "Hacer el recorrido");
        let what = Card { art: Art::Glyph('\u{E7BE}'), desc: tr("A minute around ToysRust, with Bricky, the brick in the logo.", "Un minuto por ToysRust, con Bricky, la pieza del logotipo."), control: ui.button_width(button, None), ..Card::new(tr("Tour", "Recorrido")) };
        let at = cards::card(ui, c, &what);
        if ui.button(id_of(2, "tour"), at, button, None, Button::Standard, true) {
            self.start_tour();
            ui.wake_at(ui.now);
        }
        let windows = [
            (Window::Oobe, '\u{E80F}', tr("Welcome window", "Ventana de bienvenida"), tr("Each utility and how to use it.", "Cada utilidad y cómo se usa.")),
            (Window::WhatsNew, '\u{E789}', tr("Release notes", "Notas de las versiones"), tr("What changed in each version.", "Qué ha cambiado en cada versión.")),
        ];
        for (n, (which, glyph, title, desc)) in windows.into_iter().enumerate() {
            if cards::link_card(ui, id_of(2, ("window", n)), c, &Card { art: Art::Glyph(glyph), desc, ..Card::new(title) }) {
                open_window(which, &self.data.store.root, self.data.private, self.host);
            }
        }
        outside(ui, c, '\u{E774}', tr("Website", "Página web"), "toysrust.iagoestevez.com", WEBSITE);

        cards::group(ui, c, tr("Support", "Apoyar"));
        outside(ui, c, '\u{EC32}', "Buy me a coffee", tr("A one-off thank you.", "Un gracias de una sola vez."), COFFEE);
        outside(ui, c, '\u{EB51}', "GitHub Sponsors", tr("Support the work from GitHub.", "Apoya el trabajo desde GitHub."), SPONSORS);

        cards::group(ui, c, tr("Licences", "Licencias"));
        outside(ui, c, '\u{E8D7}', tr("MIT licence", "Licencia MIT"), tr("ToysRust is free and open source.", "ToysRust es gratis y de código abierto."), &format!("{PAGE}/blob/main/LICENSE"));
        outside(ui, c, '\u{E71D}', tr("Third-party notices", "Avisos de terceros"), tr("The work of others that ToysRust includes.", "El trabajo de otros que incluye ToysRust."), &format!("{PAGE}/blob/main/THIRD-PARTY-NOTICES.md"));
    }

    fn version_card(&mut self, ui: &mut Ui, c: &mut Col) {
        let version = format!("ToysRust {} ({ARCH})", env!("CARGO_PKG_VERSION"));
        let system = format!("Windows {}", windows_build());
        let button = tr("Copy", "Copiar");
        let control = ui.button_width(button, None);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E946}'), desc: &system, control, ..Card::new(&version) });
        if ui.button(id_of(2, "copy-version"), at, button, None, Button::Standard, true) {
            ui.copy(&format!("{version}, {system}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::{click, start, temp};

    #[test]
    fn the_version_is_copied_and_goes_in_the_bug_report() {
        let root = temp("about");
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::About);
        let mut ui = start(&mut view, (1000., 4000.));
        click(&mut ui, &mut view, &format!("ToysRust {} ({ARCH}): Copy", env!("CARGO_PKG_VERSION")));
        let Clipboard::Local(copied) = &ui.clipboard else { panic!("the user's clipboard") };
        assert!(copied.contains(env!("CARGO_PKG_VERSION")) && copied.contains("Windows 10.0.") && !copied.contains('?'), "{copied}");
        let url = bug_report(&windows_build());
        assert!(url.contains("template=1-bug.yml&version=") && !url.contains(' '), "{url}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
