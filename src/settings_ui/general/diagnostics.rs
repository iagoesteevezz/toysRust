//! What helps to find out why something does not work.
use super::*;

#[derive(Default)]
pub struct State {}

impl Settings {
    pub(super) fn diagnostics_page(&mut self, _ui: &mut Ui, _c: &mut Col) {}
}
