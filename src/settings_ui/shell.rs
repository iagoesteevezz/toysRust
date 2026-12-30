//! What is around the pages, as in PowerToys' `ShellPage.xaml`: the title bar with its search box
//! and the navigation pane.
use super::{assets, cards::Art, catalog::{GROUPS, Item}, *};
use crate::lang::res;

pub const PANE: f32 = 320.;
/// Below this width the pane only shows when asked for.
pub const NARROW: f32 = 1007.;
/// From one item of the navigation to the next.
fn item_height() -> f32 {
    if crate::prefs::compact() { 34. } else { 40. }
}

const ISSUES: &str = "https://github.com/iagoesteevezz/toysRust/issues";

pub(super) struct NavItem<'a> {
    pub art: Art,
    pub label: &'a str,
    pub current: bool,
    pub child: bool,
    /// A group: open or not.
    pub group: Option<bool>,
}

pub(super) fn nav_item(ui: &mut Ui, id: Id, r: Rect, item: &NavItem) -> bool {
    let new = matches!(item.art, Art::Icon(name) if catalog::is_new(name));
    ui.label = (String::new(), if new { cards::only_here().to_string() } else { String::new() });
    let role = item.group.map_or(Role::Nav(item.current), Role::Expander);
    let st = ui.node(id, r, role, item.label, true, id_of(1, "nav"));
    ui.label = Default::default();
    if item.current {
        ui.fill(r, 4., ui.th.chosen);
    } else if st.press {
        ui.fill(r, 4., ui.th.press);
    } else if st.hover {
        ui.fill(r, 4., ui.th.hover);
    }
    let bar = ui.anim(id_of(id, "bar"), item.current as u8 as f32, 160.);
    if bar > 0. {
        ui.fill(rect(r.x, r.cy() - 8. * bar, 3., 16. * bar), 1.5, ui.th.accent);
    }
    let x = r.x + if item.child { 28. } else { 0. };
    let ink = ui.th.ink;
    match item.art {
        Art::Glyph(g) => ui.icon(g, 16., x + 20., r.cy(), ink),
        Art::Icon(name) => assets::icon(ui, name, 16., x + 20., r.cy()),
        Art::None => {}
    }
    let mut room = r.right() - x - 72.;
    if new {
        let at = r.right() - 8. - cards::pill_width(ui);
        cards::pill(ui, at, r.cy());
        room = at - x - 50.;
    }
    ui.say(item.label, BODY, x + 44., r.cy(), room, ink);
    if let Some(open) = item.group {
        ui.icon(if open { '\u{E70E}' } else { '\u{E70D}' }, 10., r.right() - 20., r.cy(), ui.th.ink2);
    }
    ui.ring(st, r.inset(1., 1.), 4.);
    ui.clicked(id)
}

impl Settings {
    /// The pane, in `area`. Returns true when a page was chosen.
    pub(super) fn navigation(&mut self, ui: &mut Ui, area: Rect) -> bool {
        let step = item_height();
        let footer = 3. * step + 9.;
        let mut chosen = None;
        let (x, w) = (area.x + 4., area.w - 8.);
        ui.scroll_area(id_of(1, "side"), rect(area.x, area.y, area.w, area.h - footer), |ui, top| {
            let mut y = top + 2.;
            let home = res("Shell_Dashboard.Content");
            let item = NavItem { art: Art::Glyph('\u{E80F}'), label: home, current: self.page == Page::Home, child: false, group: None };
            if nav_item(ui, id_of(1, home), rect(x, y, w, step - 4.), &item) {
                chosen = Some(Page::Home);
            }
            y += step;
            let inside = matches!(self.page, Page::General(_));
            let open = self.general_open.unwrap_or(inside);
            let general = res("Shell_General.Content");
            let item = NavItem { art: Art::Glyph('\u{E713}'), label: general, current: inside && !open, child: false, group: Some(open) };
            if nav_item(ui, id_of(1, general), rect(x, y, w, step - 4.), &item) {
                self.general_open = Some(!open);
                // Opening it shows its first page, as when it was a single one.
                chosen = (!open && !inside).then_some(Page::General(Part::ALL[0]));
            }
            y += step;
            for part in Part::ALL.into_iter().filter(|_| open) {
                let page = Page::General(part);
                let item = NavItem { art: Art::Glyph(part.glyph()), label: part.title(), current: self.page == page, child: true, group: None };
                if nav_item(ui, id_of(1, ("part", part.word())), rect(x, y, w, step - 4.), &item) {
                    chosen = Some(page);
                }
                y += step;
            }
            ui.fill(rect(area.x + 16., y + 2., area.w - 32., 1.), 0., ui.th.line);
            y += 9.;
            for (g, (title, icon, items)) in GROUPS.iter().enumerate() {
                let pages: Vec<(Page, Art, &str)> = items
                    .iter()
                    .map(|item| match item {
                        Item::Mouse => (Page::Mouse, Art::Icon("MouseUtils"), res("Shell_MouseUtilities.Content")),
                        Item::Module(key) => {
                            let i = ALL.iter().position(|m| m.key == *key).unwrap_or(0);
                            (Page::Module(i), Art::Icon(catalog::entry(i).icon), catalog::name(i))
                        }
                    })
                    .collect();
                let open = self.groups[g].unwrap_or_else(|| pages.iter().any(|p| p.0 == self.page));
                let item = NavItem { art: Art::Icon(icon), label: title(), current: false, child: false, group: Some(open) };
                if nav_item(ui, id_of(1, title()), rect(x, y, w, step - 4.), &item) {
                    self.groups[g] = Some(!open);
                }
                y += step;
                if !open {
                    continue;
                }
                for (page, art, label) in pages {
                    let item = NavItem { art, label, current: self.page == page, child: true, group: None };
                    if nav_item(ui, id_of(1, ("page", label)), rect(x, y, w, step - 4.), &item) {
                        chosen = Some(page);
                    }
                    y += step;
                }
            }
            y + 2.
        });
        let mut y = area.bottom() - footer;
        ui.fill(rect(area.x + 16., y + 3., area.w - 32., 1.), 0., ui.th.line);
        y += 7.;
        let links = [
            ('\u{F133}', super::catalog::own(res("OOBE_NavViewItem.Content")), Some(Window::Oobe)),
            ('\u{E789}', res("WhatIsNew_NavViewItem.Content"), Some(Window::WhatsNew)),
            ('\u{ED15}', res("Feedback_NavViewItem.Content"), None),
        ];
        for (glyph, label, which) in links {
            let item = NavItem { art: Art::Glyph(glyph), label, current: false, child: false, group: None };
            if nav_item(ui, id_of(1, label), rect(x, y, w, step - 4.), &item) {
                match which {
                    Some(which) => open_window(which, &self.data.store.root, self.data.private, self.host),
                    None => cards::open_url(ISSUES),
                }
            }
            y += step;
        }
        if let Some(page) = chosen {
            self.go(ui, page);
        }
        chosen.is_some()
    }

    /// The pane of a narrow window: a button in the title bar shows it over the page.
    pub(super) fn menu(&mut self, ui: &mut Ui) {
        let owner = id_of(1, "menu");
        let h = ui.size.1;
        ui.label = Default::default();
        let button = rect(4., 8., 40., 32.);
        if ui.button(owner, button, "", Some('\u{E700}'), crate::ui::widgets::Kind::Subtle, true) {
            ui.open(owner, true);
        }
        // The button has no text of its own.
        if let Some(n) = ui.nodes.iter_mut().rfind(|n| n.id == owner) {
            n.name = tr("Menu", "Menú").into();
        }
        ui.popup(owner, |ui, _| {
            let r = rect(0., window::CAPTION, PANE.min(ui.size.0), h - window::CAPTION);
            ui.node(id_of(owner, "face"), r, Role::Handle, "", true, 0);
            ui.fill(r, 8., ui.th.flyout);
            ui.stroke(r, 8., ui.th.flyout_line, 1.);
            if self.navigation(ui, r.inset(0., 4.)) {
                ui.close_popup();
            }
        });
    }

    pub(super) fn title_bar(&mut self, ui: &mut Ui, narrow: bool) {
        let w = ui.size.0;
        let cy = window::CAPTION / 2.;
        let mut x = 16.;
        if narrow {
            self.menu(ui);
            x = 52.;
        }
        super::mascot::logo(ui, id_of(1, "title"), 16., x + 8., cy);
        x += 28.;
        // Too narrow for both, the box wins.
        if w >= 700. {
            let title = tr("ToysRust settings", "Ajustes de ToysRust");
            x += ui.say(title, CAPTION, x, cy, 220., ui.th.ink) + 16.;
        }
        let room = w - x - 150.;
        if room >= 120. {
            let bw = room.min(580.);
            let at = rect(((w - bw) / 2.).clamp(x, x + room - bw), cy - 16., bw, ROW);
            self.search_box(ui, at);
        }
    }
}
