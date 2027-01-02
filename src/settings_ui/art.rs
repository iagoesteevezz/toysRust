//! The pictures of the utilities, drawn by us: shapes and icon glyphs, so they are sharp at any scale, follow the
//! theme and take no room in the program. Each scene is laid out on a canvas of 160 x 100, which is scaled to
//! fit and centred on a background that fills the whole picture. No words, so no language.
use crate::{settings::Argb, ui::{Ui, gfx::*}};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows_numerics::Vector2;

const BLUE: Argb = Argb::rgb(0x2F8FE8);
const RED: Argb = Argb::rgb(0xE5484D);
const GREEN: Argb = Argb::rgb(0x30A46C);
const AMBER: Argb = Argb::rgb(0xF5A623);
const VIOLET: Argb = Argb::rgb(0x8E6CEF);
const WHITE: Argb = Argb::rgb(0xFFFFFF);
const BLACK: Argb = Argb::rgb(0x101318);

/// Draws in canvas units.
struct Pen<'a> {
    ui: &'a mut Ui,
    x: f32,
    y: f32,
    s: f32,
    /// The surface of a window, the text on it and the outlines, for the theme.
    face: Argb,
    ink: Argb,
    edge: Argb,
}

impl Pen<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        rect(self.x + x * self.s, self.y + y * self.s, w * self.s, h * self.s)
    }
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.s, self.y + y * self.s)
    }
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Argb) {
        self.ui.fill(self.rect(x, y, w, h), radius * self.s, c);
    }
    #[allow(clippy::too_many_arguments)]
    fn stroke(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Argb, width: f32) {
        self.ui.stroke(self.rect(x, y, w, h), radius * self.s, c, width * self.s);
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Argb, width: f32) {
        self.ui.line(self.at(a.0, a.1), self.at(b.0, b.1), c, width * self.s);
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, c: Argb) {
        self.fill(x - r, y - r, 2. * r, 2. * r, r, c);
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, c: Argb, width: f32) {
        self.stroke(x - r, y - r, 2. * r, 2. * r, r, c, width);
    }
    /// A dashed box, as of a selection.
    fn dashes(&mut self, x: f32, y: f32, w: f32, h: f32, c: Argb) {
        let mut d = 0.;
        while d < w {
            let n = 4f32.min(w - d);
            self.line((x + d, y), (x + d + n, y), c, 1.2);
            self.line((x + d, y + h), (x + d + n, y + h), c, 1.2);
            d += 7.;
        }
        d = 0.;
        while d < h {
            let n = 4f32.min(h - d);
            self.line((x, y + d), (x, y + d + n), c, 1.2);
            self.line((x + w, y + d), (x + w, y + d + n), c, 1.2);
            d += 7.;
        }
    }
    fn glyph(&mut self, g: char, size: f32, x: f32, y: f32, c: Argb) {
        let (x, y) = self.at(x, y);
        self.ui.icon(g, size * self.s, x, y, c);
    }
    fn word(&mut self, text: &str, size: f32, x: f32, y: f32, c: Argb) {
        // The size follows the picture, not Windows' "Text size".
        let style = Style { size: size * self.s / text_scale(), ..STRONG };
        let (x, y) = self.at(x, y);
        let w = self.ui.measure(text, style) + 1.;
        self.ui.say(text, style, x - w / 2., y, w, c);
    }
    /// Lines of made up text.
    fn text(&mut self, x: f32, y: f32, widths: &[f32], c: Argb) {
        for (i, w) in widths.iter().enumerate() {
            self.fill(x, y + 7. * i as f32, *w, 3., 1.5, c);
        }
    }
    /// A window with its title bar; its contents start 12 units down.
    fn window(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.fill(x + 1.5, y + 2.5, w, h, 5., BLACK.alpha(0.18));
        self.fill(x, y, w, h, 5., self.face);
        self.fill(x + 5., y + 4., (w * 0.35).min(30.), 3., 1.5, self.ink.alpha(0.45));
        for i in 0..3 {
            self.dot(x + w - 6. - 6. * i as f32, y + 5.5, 1.6, if i == 0 { RED } else { self.ink.alpha(0.3) });
        }
        self.line((x, y + 11.), (x + w, y + 11.), self.edge, 0.8);
        self.stroke(x, y, w, h, 5., self.edge, 0.8);
    }
    fn key(&mut self, x: f32, y: f32, w: f32, label: &str) {
        self.fill(x, y + 2., w, 18., 4., BLACK.alpha(0.25));
        self.fill(x, y, w, 18., 4., self.face);
        self.stroke(x, y, w, 18., 4., self.edge, 0.8);
        if label == "win" {
            for (dx, dy) in [(0., 0.), (5., 0.), (0., 5.), (5., 5.)] {
                self.fill(x + w / 2. - 4.5 + dx, y + 4.5 + dy, 4., 4., 0.5, BLUE);
            }
        } else {
            self.word(label, 9., x + w / 2., y + 9., self.ink);
        }
    }
    fn polygon(&mut self, points: &[(f32, f32)], fill: Argb, line: Argb) {
        let points: Vec<Vector2> = points.iter().map(|p| self.at(p.0, p.1)).map(|(x, y)| Vector2 { x, y }).collect();
        let width = self.s;
        let bounds = rect(self.x, self.y, 160. * self.s, 100. * self.s);
        let color = |c: Argb| D2D1_COLOR_F { r: c.r as f32 / 255., g: c.g as f32 / 255., b: c.b as f32 / 255., a: c.a as f32 / 255. };
        let look: Vec<u32> = points.iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]).chain([fill, line].map(|c| u32::from_be_bytes([c.a, c.r, c.g, c.b]))).collect();
        self.ui.custom_as(bounds, look, move |ctx| unsafe {
            let shape = ctx.GetFactory()?.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(&points[1..]);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            ctx.FillGeometry(&shape, &ctx.CreateSolidColorBrush(&color(fill), None)?, None);
            ctx.DrawGeometry(&shape, &ctx.CreateSolidColorBrush(&color(line), None)?, width, None::<&ID2D1StrokeStyle>);
            Ok(())
        });
    }
    /// The mouse pointer, its tip at the point.
    fn cursor(&mut self, x: f32, y: f32, size: f32) {
        let k = size / 16.;
        let shape = [(0., 0.), (0., 16.), (4., 12.5), (6.5, 18.), (9.5, 16.7), (7., 11.3), (12., 11.)];
        self.polygon(&shape.map(|p| (x + p.0 * k, y + p.1 * k)), WHITE, BLACK);
    }
    /// A small picture of hills.
    fn photo(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.fill(x, y, w, h, 2., Argb::rgb(0x7CC4F2));
        self.dot(x + w * 0.75, y + h * 0.28, h * 0.12, Argb::rgb(0xFFE08A));
        self.polygon(&[(x, y + h), (x + w * 0.35, y + h * 0.4), (x + w * 0.7, y + h)], GREEN, GREEN);
        self.polygon(&[(x + w * 0.45, y + h), (x + w * 0.72, y + h * 0.6), (x + w, y + h)], Argb::rgb(0x23845A), Argb::rgb(0x23845A));
    }
    fn arrow(&mut self, x: f32, y: f32) {
        self.dot(x, y, 9., BLUE);
        self.glyph('\u{E72A}', 9., x, y, WHITE);
    }
    fn screen(&mut self, x: f32, y: f32, w: f32, h: f32, c: Argb) {
        self.fill(x + w / 2. - 4., y + h, 8., 7., 0., self.ink.alpha(0.5));
        self.fill(x + w / 2. - 11., y + h + 6., 22., 3., 1.5, self.ink.alpha(0.5));
        self.fill(x, y, w, h, 4., BLACK);
        self.fill(x + 2.5, y + 2.5, w - 5., h - 5., 2., c);
    }
    /// A window that lists files, `marked` of them in colour.
    fn files(&mut self, x: f32, y: f32, w: f32, rows: usize, marked: Argb) {
        self.window(x, y, w, 18. + 13. * rows as f32);
        for i in 0..rows {
            let at = y + 16. + 13. * i as f32;
            self.glyph('\u{E8A5}', 9., x + 10., at + 4.5, marked);
            self.text(x + 18., at + 3., &[(w - 30.) * [0.9, 0.65, 0.8, 0.55][i % 4]], self.ink.alpha(0.4));
        }
    }
}

type Scene = fn(&mut Pen);

/// By the name `catalog` and the welcome window know each picture.
const SCENES: &[(&str, Scene)] = &[
    ("AdvancedPaste", |p| {
        p.window(14., 14., 82., 72.);
        p.text(22., 34., &[60., 48., 56., 30.], p.ink.alpha(0.3));
        p.fill(68., 30., 78., 60., 6., p.face);
        p.stroke(68., 30., 78., 60., 6., BLUE, 1.2);
        for (i, (g, c)) in [('\u{E77F}', BLUE), ('\u{E8A5}', VIOLET), ('\u{E943}', AMBER)].into_iter().enumerate() {
            let y = 37. + 17. * i as f32;
            if i == 0 {
                p.fill(72., y - 3., 70., 15., 4., BLUE.alpha(0.18));
            }
            p.glyph(g, 10., 81., y + 4.5, c);
            p.text(92., y + 3., &[40.], p.ink.alpha(0.45));
        }
    }),
    ("AlwaysOnTop", |p| {
        p.window(16., 34., 84., 54.);
        p.text(24., 54., &[50., 62., 40.], p.ink.alpha(0.25));
        p.window(52., 16., 92., 60.);
        p.stroke(52., 16., 92., 60., 5., BLUE, 2.5);
        p.text(60., 36., &[70., 54., 66., 36.], p.ink.alpha(0.4));
        p.dot(142., 18., 11., BLUE);
        p.glyph('\u{E718}', 12., 142., 18., WHITE);
    }),
    ("Awake", |p| {
        p.screen(34., 14., 92., 62., Argb::rgb(0x1D3766));
        p.dot(80., 45., 19., AMBER);
        p.glyph('\u{EC32}', 22., 80., 45., WHITE);
        p.glyph('\u{E706}', 12., 46., 27., Argb::rgb(0xFFE08A));
    }),
    ("CmdNotFound", |p| {
        p.fill(16., 16., 128., 68., 6., BLACK);
        p.word("PS>", 8., 30., 29., Argb::rgb(0x6CCB5F));
        p.text(42., 27.5, &[34.], WHITE.alpha(0.85));
        p.text(24., 39., &[92., 64.], RED.alpha(0.85));
        p.fill(24., 57., 112., 18., 4., AMBER.alpha(0.18));
        p.glyph('\u{EA80}', 10., 33., 66., AMBER);
        p.text(43., 64.5, &[78.], AMBER);
    }),
    ("CmdPal", |p| {
        p.fill(20., 16., 120., 70., 8., p.face);
        p.stroke(20., 16., 120., 70., 8., p.edge, 0.8);
        p.glyph('\u{E721}', 11., 32., 28., BLUE);
        p.text(43., 26.5, &[48.], p.ink.alpha(0.7));
        p.line((20., 40.), (140., 40.), p.edge, 0.8);
        for (i, c) in [BLUE, VIOLET, GREEN].into_iter().enumerate() {
            let y = 45. + 13. * i as f32;
            if i == 0 {
                p.fill(24., y - 2., 112., 12., 3., BLUE.alpha(0.2));
            }
            p.fill(29., y, 8., 8., 2., c);
            p.text(43., y + 2.5, &[[58., 70., 46.][i]], p.ink.alpha(0.45));
        }
    }),
    ("ColorPicker", |p| {
        p.window(14., 14., 100., 70.);
        for (i, c) in [RED, AMBER, GREEN, BLUE, VIOLET].into_iter().enumerate() {
            p.fill(20. + 18. * i as f32, 32., 16., 42., 3., c);
        }
        p.ring(73., 53., 6., WHITE, 1.5);
        p.fill(84., 58., 64., 28., 6., p.face);
        p.stroke(84., 58., 64., 28., 6., p.edge, 0.8);
        p.fill(90., 64., 16., 16., 3., BLUE);
        p.word("#2F8FE8", 7.5, 126., 72., p.ink);
        p.glyph('\u{EF3C}', 16., 84., 41., WHITE);
    }),
    ("CropAndLock", |p| {
        p.window(14., 14., 100., 70.);
        p.photo(22., 32., 84., 44.);
        p.dashes(48., 40., 46., 30., WHITE);
        p.fill(92., 46., 54., 40., 5., p.face);
        p.photo(95., 49., 48., 34.);
        p.stroke(92., 46., 54., 40., 5., BLUE, 1.5);
        p.dot(144., 48., 8., BLUE);
        p.glyph('\u{E72E}', 8., 144., 48., WHITE);
    }),
    ("EnvironmentVariables", |p| {
        p.window(18., 14., 124., 72.);
        for (i, name) in ["PATH", "TEMP", "HOME"].into_iter().enumerate() {
            let y = 32. + 17. * i as f32;
            p.fill(26., y, 34., 12., 3., BLUE.alpha(0.2));
            p.word(name, 6.5, 43., y + 6., BLUE);
            p.word("=", 8., 67., y + 6., p.ink);
            p.text(75., y + 4.5, &[[56., 42., 50.][i]], p.ink.alpha(0.4));
        }
    }),
    ("FancyZones", |p| {
        p.screen(20., 10., 120., 74., Argb::rgb(0x1D3766));
        for (x, y, w, h) in [(25., 15., 58., 64.), (86., 15., 49., 30.), (86., 48., 49., 31.)] {
            p.fill(x, y, w, h, 3., BLUE.alpha(0.35));
            p.stroke(x, y, w, h, 3., Argb::rgb(0x8FC8FF), 1.);
        }
        p.window(74., 42., 48., 32.);
        p.cursor(100., 47., 14.);
    }),
    ("FileExplorer", explorer),
    ("FileExplorerPreview", explorer),
    ("FileLocksmith", |p| {
        p.files(18., 18., 92., 4, BLUE);
        p.dot(114., 58., 24., AMBER);
        p.glyph('\u{E72E}', 26., 114., 58., WHITE);
    }),
    ("GrabAndMove", |p| {
        p.dashes(18., 16., 82., 54., p.ink.alpha(0.6));
        p.window(52., 30., 88., 58.);
        p.text(60., 50., &[66., 50., 60.], p.ink.alpha(0.3));
        p.key(14., 68., 30., "Alt");
        p.cursor(96., 56., 18.);
    }),
    ("HostsFileEditor", |p| {
        p.window(18., 14., 124., 72.);
        for (i, on) in [true, true, false].into_iter().enumerate() {
            let y = 33. + 17. * i as f32;
            p.glyph('\u{E774}', 10., 30., y + 4., BLUE);
            p.word(["127.0.0.1", "10.0.0.12", "0.0.0.0"][i], 7., 60., y + 4., p.ink);
            p.text(85., y + 2.5, &[[24., 18., 22.][i]], p.ink.alpha(0.35));
            p.fill(116., y - 1., 18., 10., 5., if on { BLUE } else { p.ink.alpha(0.25) });
            p.dot(if on { 129. } else { 121. }, y + 4., 3.5, WHITE);
        }
    }),
    ("ImageResizer", |p| {
        p.photo(16., 20., 82., 60.);
        p.arrow(108., 50.);
        p.photo(120., 56., 30., 22.);
        p.dashes(12., 16., 90., 68., p.ink.alpha(0.55));
    }),
    ("KBM", |p| {
        p.key(20., 41., 36., "Caps");
        p.arrow(80., 50.);
        p.key(104., 41., 36., "Ctrl");
        p.glyph('\u{E765}', 22., 80., 20., p.ink);
        p.text(52., 74., &[56.], p.ink.alpha(0.2));
    }),
    ("LightSwitch", |p| {
        p.window(16., 18., 128., 64.);
        p.fill(80., 31., 61., 48., 3., BLACK);
        p.fill(19., 31., 61., 48., 3., Argb::rgb(0xF4F7FB));
        p.glyph('\u{E706}', 24., 46., 55., AMBER);
        p.glyph('\u{E708}', 22., 114., 55., Argb::rgb(0xBFD8FF));
        p.fill(66., 70., 28., 15., 7.5, BLUE);
        p.dot(86.5, 77.5, 5.5, WHITE);
    }),
    ("MouseUtils", |p| {
        p.dot(80., 50., 40., AMBER.alpha(0.16));
        p.ring(80., 50., 26., AMBER, 1.5);
        p.line((80., 6.), (80., 40.), RED, 1.5);
        p.line((80., 60.), (80., 94.), RED, 1.5);
        p.line((14., 50.), (70., 50.), RED, 1.5);
        p.line((90., 50.), (146., 50.), RED, 1.5);
        p.cursor(80., 50., 22.);
    }),
    ("MouseWithoutBorders", |p| {
        p.screen(10., 22., 62., 46., Argb::rgb(0x1D3766));
        p.screen(88., 22., 62., 46., Argb::rgb(0x3A2D68));
        for x in [34., 50., 66., 82., 98.] {
            p.dot(x, 58. - (x - 34.) * (98. - x) * 0.012, 1.6, WHITE.alpha(0.8));
        }
        p.cursor(108., 40., 16.);
    }),
    ("NewPlus", |p| {
        p.files(20., 22., 74., 3, p.ink.alpha(0.5));
        p.fill(74., 34., 68., 54., 5., p.face);
        p.stroke(74., 34., 68., 54., 5., p.edge, 0.8);
        for (i, g) in ['\u{E8B7}', '\u{E8A5}', '\u{EB9F}'].into_iter().enumerate() {
            let y = 42. + 15. * i as f32;
            p.glyph(g, 10., 85., y + 3., [AMBER, BLUE, GREEN][i]);
            p.text(95., y + 1.5, &[38.], p.ink.alpha(0.45));
        }
        p.dot(130., 26., 13., GREEN);
        p.glyph('\u{E710}', 13., 130., 26., WHITE);
    }),
    ("Peek", |p| {
        p.files(10., 24., 62., 4, BLUE);
        p.window(58., 14., 92., 72.);
        p.photo(64., 30., 80., 50.);
        p.key(24., 76., 40., "Space");
    }),
    ("PowerDisplay", |p| {
        p.screen(16., 14., 86., 58., Argb::rgb(0x2B5DA8));
        p.glyph('\u{E706}', 26., 59., 43., Argb::rgb(0xFFE08A));
        p.fill(96., 30., 50., 58., 6., p.face);
        p.stroke(96., 30., 50., 58., 6., p.edge, 0.8);
        for (i, v) in [0.75, 0.45].into_iter().enumerate() {
            let x = 110. + 22. * i as f32;
            p.fill(x - 1.5, 38., 3., 34., 1.5, p.ink.alpha(0.25));
            p.fill(x - 1.5, 72. - 34. * v, 3., 34. * v, 1.5, BLUE);
            p.dot(x, 72. - 34. * v, 5., BLUE);
            p.glyph(['\u{E706}', '\u{E793}'][i], 9., x, 81., p.ink);
        }
    }),
    ("PowerRename", |p| {
        p.window(12., 14., 136., 72.);
        for i in 0..3 {
            let y = 34. + 16. * i as f32;
            p.glyph('\u{EB9F}', 9., 24., y + 3., GREEN);
            p.text(32., y + 1.5, &[[30., 24., 34.][i]], p.ink.alpha(0.4));
            p.glyph('\u{E72A}', 8., 76., y + 3., p.ink);
            p.fill(88., y - 2., 50., 10., 3., BLUE.alpha(0.18));
            p.word(["IMG_001", "IMG_002", "IMG_003"][i], 6.5, 113., y + 3., BLUE);
        }
    }),
    ("PowerToysRun", run),
    ("Run", run),
    ("QuickAccent", |p| {
        p.fill(24., 18., 112., 28., 6., p.face);
        p.stroke(24., 18., 112., 28., 6., p.edge, 0.8);
        p.fill(48., 22., 20., 20., 4., BLUE);
        for (i, c) in ["é", "è", "ê", "ë", "ē"].into_iter().enumerate() {
            p.word(c, 12., 36. + 22. * i as f32, 32., if i == 1 { WHITE } else { p.ink });
        }
        p.key(44., 62., 20., "E");
        p.word("+", 11., 74., 71., p.ink);
        p.key(84., 62., 36., "\u{2423}");
    }),
    ("RegistryPreview", |p| {
        p.window(14., 14., 132., 72.);
        p.line((64., 25.), (64., 86.), p.edge, 0.8);
        for (i, x) in [0., 8., 16., 16.].into_iter().enumerate() {
            let y = 34. + 12. * i as f32;
            p.glyph('\u{E8B7}', 8., 22. + x, y, AMBER);
            p.text(29. + x, y - 1.5, &[26. - x], p.ink.alpha(0.4));
        }
        for i in 0..4 {
            let y = 34. + 12. * i as f32;
            p.word("ab", 7., 74., y - 0.5, RED);
            p.text(83., y - 1.5, &[[24., 18., 28., 14.][i]], p.ink.alpha(0.45));
            p.text(118., y - 1.5, &[[18., 22., 12., 20.][i]], p.ink.alpha(0.25));
        }
    }),
    ("ScreenRuler", |p| {
        p.window(16., 14., 128., 72.);
        p.fill(32., 40., 46., 28., 3., BLUE.alpha(0.3));
        p.fill(100., 40., 30., 28., 3., VIOLET.alpha(0.3));
        p.line((78., 54.), (100., 54.), RED, 1.2);
        p.line((78., 48.), (78., 60.), RED, 1.2);
        p.line((100., 48.), (100., 60.), RED, 1.2);
        p.fill(75., 66., 28., 13., 4., BLACK);
        p.word("128", 8., 89., 72.5, WHITE);
    }),
    ("ShortcutGuide", |p| {
        p.fill(14., 14., 132., 72., 8., p.face);
        p.stroke(14., 14., 132., 72., 8., p.edge, 0.8);
        for (i, k) in ["E", "D", "L", "R"].into_iter().enumerate() {
            let (x, y) = (22. + 62. * (i % 2) as f32, 24. + 30. * (i / 2) as f32);
            p.key(x, y, 18., "win");
            p.key(x + 21., y, 18., k);
            p.text(x + 44., y + 7.5, &[13.], p.ink.alpha(0.4));
        }
    }),
    ("TextExtractor", |p| {
        p.photo(14., 16., 90., 68.);
        p.fill(24., 30., 66., 34., 2., BLACK.alpha(0.55));
        p.word("Aa Bb Cc", 11., 57., 47., WHITE);
        p.dashes(24., 30., 66., 34., WHITE);
        p.arrow(108., 50.);
        p.fill(116., 28., 34., 44., 4., p.face);
        p.stroke(116., 28., 34., 44., 4., p.edge, 0.8);
        p.text(122., 37., &[22., 18., 22., 12.], p.ink.alpha(0.55));
    }),
    ("WindowHopper", |p| {
        for (i, x) in [12., 58., 104.].into_iter().enumerate() {
            p.window(x, 20., 44., 36.);
            p.text(x + 6., 36., &[30., 22.], [BLUE, VIOLET, GREEN][i].alpha(0.8));
        }
        p.stroke(56., 18., 48., 40., 6., BLUE, 2.);
        p.key(52., 68., 28., "Alt");
        p.key(84., 68., 24., "`");
    }),
    ("Workspaces", |p| {
        p.screen(20., 10., 120., 74., Argb::rgb(0x1D3766));
        p.window(27., 17., 60., 58.);
        p.text(33., 34., &[44., 34., 40., 24.], BLUE.alpha(0.8));
        p.window(91., 17., 42., 27.);
        p.window(91., 48., 42., 27.);
        p.dot(138., 76., 12., GREEN);
        p.glyph('\u{E768}', 11., 138., 76., WHITE);
    }),
    ("HotCorners", |p| {
        p.screen(20., 10., 120., 74., Argb::rgb(0x1D3766));
        for (r, a) in [(40., 0.25), (27., 0.45), (14., 0.9)] {
            p.fill(22.5, 12.5, r, r, r * 0.45, AMBER.alpha(a));
        }
        p.window(70., 32., 54., 36.);
        p.text(76., 48., &[40., 30.], p.ink.alpha(0.4));
        p.cursor(25., 15., 20.);
    }),
    ("MicMute", |p| {
        p.window(14., 16., 92., 66.);
        for (i, c) in [BLUE, GREEN, VIOLET, AMBER].into_iter().enumerate() {
            let (x, y) = (22. + 40. * (i % 2) as f32, 32. + 23. * (i / 2) as f32);
            p.fill(x, y, 36., 19., 3., c.alpha(0.35));
            p.dot(x + 18., y + 9.5, 5., c);
        }
        p.dot(118., 56., 26., BLACK.alpha(0.85));
        p.glyph('\u{E720}', 26., 118., 56., WHITE);
        p.line((102., 72.), (134., 40.), RED, 4.);
    }),
    ("AudioSwitch", |p| {
        p.window(12., 14., 136., 72.);
        for (x, glyph, c) in [(46., '\u{E7F5}', BLUE), (114., '\u{E7F6}', GREEN)] {
            p.dot(x, 52., 24., c.alpha(0.3));
            p.glyph(glyph, 26., x, 52., p.ink);
        }
        p.glyph('\u{E8AB}', 16., 80., 52., p.ink.alpha(0.7));
    }),
    ("DropShelf", |p| {
        p.window(10., 12., 76., 56.);
        p.text(18., 32., &[52., 38., 46.], p.ink.alpha(0.25));
        // The shelf, with what was left on it.
        p.fill(94., 20., 54., 66., 7., p.face);
        p.stroke(94., 20., 54., 66., 7., BLUE, 2.);
        for (y, glyph, c) in [(30., '\u{E8A5}', BLUE), (48., '\u{EB9F}', GREEN), (66., '\u{E71B}', RED)] {
            p.fill(101., y, 40., 14., 3., c.alpha(0.22));
            p.glyph(glyph, 10., 108., y + 7., p.ink);
            p.fill(117., y + 5., 20., 4., 2., p.ink.alpha(0.4));
        }
        // The way a shake goes.
        p.line((44., 82.), (78., 82.), p.ink.alpha(0.7), 2.);
        p.glyph('\u{E8AB}', 16., 30., 82., p.ink);
    }),
    ("ActiveWindow", |p| {
        p.window(12., 12., 66., 44.);
        p.window(86., 50., 62., 40.);
        p.fill(0., 0., 160., 100., 0., BLACK.alpha(0.45));
        p.window(42., 26., 78., 50.);
        p.text(50., 45., &[60., 46., 54.], p.ink.alpha(0.4));
        p.stroke(40., 24., 82., 54., 6., BLUE, 3.);
    }),
    ("KeysOnScreen", |p| {
        p.screen(20., 8., 120., 76., Argb::rgb(0x1D3766));
        p.window(30., 16., 72., 36.);
        p.text(36., 32., &[56., 40.], p.ink.alpha(0.4));
        p.fill(40., 55., 80., 24., 6., BLACK.alpha(0.9));
        p.stroke(40., 55., 80., 24., 6., WHITE.alpha(0.35), 0.8);
        p.key(46., 58., 28., "Ctrl");
        p.word("+", 10., 80., 67., WHITE);
        p.key(86., 58., 28., "C");
    }),
    ("ReopenWindow", |p| {
        p.dashes(14., 12., 96., 60., p.ink.alpha(0.45));
        p.window(40., 30., 106., 60.);
        p.text(52., 52., &[70., 48., 60.], p.ink.alpha(0.3));
        p.dot(36., 58., 20., BLUE);
        p.glyph('\u{E7A7}', 20., 36., 58., WHITE);
    }),
    ("ZoomIt", |p| {
        p.window(16., 14., 112., 72.);
        p.text(26., 36., &[86., 66., 90., 52., 74., 40.], p.ink.alpha(0.25));
        p.line((112., 70.), (134., 90.), p.ink, 6.);
        p.dot(96., 52., 28., p.face);
        p.text(78., 43., &[36.], p.ink.alpha(0.7));
        p.fill(78., 53., 28., 6., 3., p.ink.alpha(0.7));
        p.ring(96., 52., 28., BLUE, 3.);
        p.line((76., 66.), (116., 64.), RED, 1.8);
    }),
];

fn explorer(p: &mut Pen) {
    p.files(12., 18., 70., 4, BLUE);
    p.window(72., 24., 76., 62.);
    p.word("# README", 8., 100., 44., p.ink);
    p.text(80., 53., &[58., 46., 54.], p.ink.alpha(0.35));
}

fn run(p: &mut Pen) {
    p.fill(18., 16., 124., 22., 6., p.face);
    p.stroke(18., 16., 124., 22., 6., BLUE, 1.2);
    p.glyph('\u{E721}', 11., 30., 27., BLUE);
    p.text(41., 25.5, &[40.], p.ink.alpha(0.7));
    p.fill(18., 42., 124., 44., 6., p.face);
    p.stroke(18., 42., 124., 44., 6., p.edge, 0.8);
    for (i, g) in ['\u{E8EF}', '\u{E8B7}', '\u{E713}'].into_iter().enumerate() {
        let y = 47. + 13. * i as f32;
        p.glyph(g, 9., 30., y + 4., [GREEN, AMBER, VIOLET][i]);
        p.text(41., y + 2.5, &[[62., 48., 74.][i]], p.ink.alpha(0.45));
    }
}

/// The picture of `name` filling `r`; nothing for a name we have none of.
pub fn draw(ui: &mut Ui, name: &str, r: Rect, radius: f32) {
    let Some((_, paint)) = SCENES.iter().find(|s| s.0 == name) else { return };
    let th = ui.th.clone();
    let (from, to) = if th.contrast { (th.back, th.back) } else if th.dark { (Argb::rgb(0x24365C), Argb::rgb(0x151B30)) } else { (Argb::rgb(0xE3F0FD), Argb::rgb(0xC3DAF6)) };
    let (face, ink) = if th.contrast { (th.back, th.ink) } else if th.dark { (Argb::rgb(0x2D2F36), Argb::rgb(0xE8EAF0)) } else { (WHITE, Argb::rgb(0x2A2F3A)) };
    ui.gradient(r, radius, from, to, true);
    // A margin around the canvas.
    let s = (r.w / 164.).min(r.h / 104.);
    let scene = |ui: &mut Ui| ui.clipped(r, |ui| {
        let edge = ink.alpha(if th.contrast { 1. } else { 0.18 });
        paint(&mut Pen { ui, x: r.cx() - 80. * s, y: r.cy() - 50. * s, s, face, ink, edge });
    });
    ui.straight(r, scene);
}

/// Whether there is a picture of `name`.
#[cfg(test)]
pub fn has(name: &str) -> bool {
    SCENES.iter().any(|s| s.0 == name)
}
