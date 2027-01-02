//! Whether the mouse is being shaken while something is dragged. Pure.
//! Parts from Samtix (MIT), Copyright (c) 2026 Samtix Software Solutions and Samtix contributors
use std::collections::VecDeque;

/// (shortest stroke in pixels at 96 dpi, changes of direction needed) for low, medium and high sensitivity.
const LEVELS: [(i32, usize); 3] = [(70, 5), (45, 4), (30, 3)];
/// The changes of direction count only this close together.
const WINDOW_MS: u64 = 900;

/// A quick zig-zag from side to side: strokes shorter than the minimum are jitter, and slow ones expire.
#[derive(Default)]
pub struct Shake {
    stroke: i32,
    needed: usize,
    dir: i32,
    /// Where the stroke started, or the furthest it got.
    far: i32,
    last: Option<u64>,
    turns: VecDeque<u64>,
}

impl Shake {
    /// `level` is 0 to 2, `scale` that of the screen.
    pub fn new(level: usize, scale: f32) -> Self {
        let (stroke, needed) = LEVELS[level.min(2)];
        Self { stroke: (stroke as f32 * scale) as i32, needed, ..Default::default() }
    }
    pub fn moved(&mut self, x: i32, now: u64) -> bool {
        if self.last.replace(now).is_none_or(|t| now.saturating_sub(t) > WINDOW_MS) {
            (self.dir, self.far) = (0, x);
            self.turns.clear();
            return false;
        }
        let d = x - self.far;
        if self.dir == 0 {
            if d.abs() >= self.stroke {
                (self.dir, self.far) = (d.signum(), x);
            }
        } else if d.signum() == self.dir {
            self.far = x;
        } else if d.abs() >= self.stroke {
            (self.dir, self.far) = (-self.dir, x);
            self.turns.push_back(now);
        }
        while self.turns.front().is_some_and(|t| now.saturating_sub(*t) > WINDOW_MS) {
            self.turns.pop_front();
        }
        let hit = self.turns.len() >= self.needed;
        if hit {
            self.turns.clear();
        }
        hit
    }
}

/// Windows says nothing when a drag starts, but while OLE drags something the thread in front has the mouse
/// captured by this hidden window of OLE. Moving a window, selecting text or drawing capture it otherwise.
pub fn is_drag(moving_a_window: bool, capture_class: &str) -> bool {
    !moving_a_window && capture_class == "CLIPBRDWNDCLASS"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes through the points in steps, each leg taking `leg_ms`.
    fn path(level: usize, points: &[i32], leg_ms: u64) -> bool {
        let mut s = Shake::new(level, 1.);
        let (mut now, mut hit) = (1000, s.moved(0, 1000));
        let mut from = 0;
        for &to in points {
            for step in 1..=8 {
                now += leg_ms / 8;
                hit |= s.moved(from + (to - from) * step / 8, now);
            }
            from = to;
        }
        hit
    }

    #[test]
    fn only_a_real_shake_counts() {
        let zigzag = [150, 0, 150, 0, 150, 0, 150];
        assert!(path(1, &zigzag, 120));
        // Straight drag, however long.
        assert!(!path(1, &[300, 900, 2000, 3000], 200));
        // Back and forth looking for a folder.
        assert!(!path(1, &zigzag, 800));
        // Jitter.
        assert!(!path(2, &[12, 0, 12, 0, 12, 0, 12, 0, 12, 0], 80));
        // Small strokes only count at high sensitivity.
        let small = [36, 0, 36, 0, 36, 0];
        assert!(path(2, &small, 100) && !path(1, &small, 100) && !path(0, &small, 100));
    }

    #[test]
    fn dragging_a_window_is_not_dragging_files() {
        assert!(is_drag(false, "CLIPBRDWNDCLASS"));
        assert!(!is_drag(true, "CLIPBRDWNDCLASS"));
        assert!(!is_drag(true, "CabinetWClass") && !is_drag(false, "Edit") && !is_drag(false, ""));
    }
}
