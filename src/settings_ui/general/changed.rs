//! Every setting that is not as it came.
use super::*;

#[derive(Default)]
pub struct State {}

impl Settings {
    pub(super) fn changed_page(&mut self, _ui: &mut Ui, _c: &mut Col) {}
}
