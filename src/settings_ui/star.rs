//! Every now and then, a card in the corner of the window asks for a star on GitHub.
use super::*;
use crate::ui::widgets::Kind as Button;

const KEY: &str = "ask_star";
const DAY: i64 = 24 * 60 * 60;

/// What is saved, and the time in seconds: whether to ask now, and what to save instead. The first time comes a day after
/// the settings are first opened, the next ones every 30 days, and none after an answer, saved as `false`.
fn turn(saved: &Value, now: i64) -> Option<(bool, Value)> {
    match (saved, saved.as_i64()) {
        (Value::Bool(false), _) => None,
        (_, Some(next)) => (now >= next).then(|| (true, json!(now + 30 * DAY))),
        _ => Some((false, json!(now + DAY))),
    }
}

impl Settings {
    /// Called when the window opens.
    pub(super) fn remind_star(&mut self, now: i64) {
        if let Some((ask, next)) = turn(&self.data.own[KEY], now) {
            self.data.save_own(KEY, next);
            // If it cannot be remembered, it would come back every time.
            self.star = ask && self.data.error.is_none();
        }
    }

    /// Over the page, at the bottom right.
    pub(super) fn star_card(&mut self, ui: &mut Ui) {
        if !self.star || self.tour.is_some() {
            return;
        }
        let title = tr("Star ToysRust on GitHub", "Dar una estrella a ToysRust en GitHub");
        let text = tr("ToysRust is free and open source. A star helps more people find it.", "ToysRust es gratis y de código abierto. Una estrella ayuda a que más gente lo descubra.");
        let give = tr("Give a star", "Dar una estrella");
        let never = tr("Don't show again", "No volver a mostrar");
        let (sw, sh) = ui.size;
        let w = 420f32.min(sw - 32.);
        let inner = w - 32.;
        let column = inner - 52.;
        let title_h = ui.paragraph_height(title, HEADING, column - 32.);
        let text_h = ui.paragraph_height(text, BODY, column);
        let top = (title_h + 4. + text_h).max(40.);
        let (gw, nw) = (ui.button_width(give, Some('\u{E734}')), ui.button_width(never, None));
        // Large text puts one button under the other.
        let beside = gw + 8. + nw <= inner;
        let h = 16. + top + 16. + if beside { ROW } else { 2. * ROW + 8. } + 16.;
        let r = rect(sw - w - 16., sh - h - 16., w, h);
        let id = id_of(13, "star");

        ui.label = Default::default();
        ui.node(id, r, Role::Alert, &format!("{title}. {text}"), true, 0);
        ui.fill(r, 8., ui.th.flyout.solid());
        ui.stroke(r, 8., ui.th.flyout_line, 1.);
        let (x, y) = (r.x + 16., r.y + 16.);
        let gold = ui.tone(crate::ui::widgets::Tone::Warn);
        ui.fill(rect(x, y, 40., 40.), 6., gold.alpha(0.18));
        ui.icon('\u{E734}', 20., x + 20., y + 20., gold);
        ui.paragraph(title, HEADING, x + 52., y, column - 32., ui.th.ink);
        ui.paragraph(text, BODY, x + 52., y + title_h + 4., column, ui.th.ink2);

        let foot = y + top + 16.;
        let (give_at, never_at) = if beside {
            (rect(x, foot, inner - nw - 8., ROW), rect(x + inner - nw, foot, nw, ROW))
        } else {
            (rect(x, foot, inner, ROW), rect(x, foot + ROW + 8., inner, ROW))
        };
        let gave = ui.button(id_of(id, "give"), give_at, give, Some('\u{E734}'), Button::Accent, true);
        if gave {
            cards::open_url(crate::update::PAGE);
        }
        if ui.button(id_of(id, "never"), never_at, never, None, Button::Standard, true) || gave {
            self.data.save_own(KEY, json!(false));
            self.star = false;
        }
        ui.label = (tr("Close", "Cerrar").to_string(), String::new());
        let close = rect(r.right() - 40., r.y + 8., 32., 32.);
        if ui.button(id_of(id, "close"), close, "", None, Button::Subtle, true) {
            self.star = false;
        }
        ui.icon('\u{E8BB}', 10., close.cx(), close.cy(), ui.th.ink);
        ui.label = Default::default();
        if !self.star {
            ui.wake_at(ui.now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_day_then_every_month_and_never_after_an_answer() {
        assert_eq!(turn(&Value::Null, 1000), Some((false, json!(1000 + DAY))));
        assert_eq!(turn(&json!("later"), 1000), Some((false, json!(1000 + DAY))));
        assert_eq!(turn(&json!(1000 + DAY), 999 + DAY), None);
        assert_eq!(turn(&json!(1000 + DAY), 1000 + DAY), Some((true, json!(1000 + 31 * DAY))));
        assert_eq!(turn(&json!(false), i64::MAX), None);
    }
}
