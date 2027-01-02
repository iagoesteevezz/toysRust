//! How each kind of content is shown.
use super::{
    draw::{self, Picture},
    highlight::{self, Language, State},
    host::Player,
    kind::{self, size_text},
    load::{self, Found, Part},
    markdown::{Block, Rich},
    shell::Entry,
};
use crate::{app::tr, settings::Argb, ui::{gfx::*, widgets::{Kind, Span}, *}};
use std::{collections::{HashMap, HashSet}, rc::Rc};
use windows::Data::Pdf::PdfDocument;

pub enum Shown {
    Loading,
    Card { icon: Option<Rc<Picture>>, note: String, used: Option<f32> },
    /// Its parts, the largest first, and whether some of it could not be opened.
    Folder { icon: Option<Rc<Picture>>, note: String, parts: Vec<Part>, closed: bool },
    /// Drawn by the web view over this area.
    Web { url: String, folder: String },
    Image { frames: Vec<(Rc<Picture>, u32)>, size: (u32, u32), at: usize, next: f64 },
    Svg { data: Rc<Vec<u8>>, size: (f32, f32) },
    Code(Code),
    Markdown(Document),
    Pdf { document: PdfDocument, sizes: Vec<(f32, f32)>, pages: HashMap<usize, (u32, Option<Rc<Picture>>)> },
    Audio { cover: Option<Rc<Picture>>, tags: Vec<String> },
    Video,
    Archive { entries: Vec<Entry>, all: bool },
    Handler(windows::core::GUID),
}

pub struct Code {
    lines: Vec<String>,
    language: Option<&'static Language>,
    /// What is open at the start of each line.
    states: Vec<State>,
    /// For the width in columns it was broken at.
    rows: (usize, Vec<(usize, usize, usize)>),
    widest: usize,
}

impl Code {
    pub fn new(lines: Vec<String>, name: &str) -> Code {
        let lines: Vec<String> = lines.into_iter().map(|l| l.replace('\t', "    ")).collect();
        let language = highlight::language(name);
        let mut state = State::Code;
        let states = lines.iter().map(|l| {
            let at_start = state;
            if let Some(language) = language {
                language.line(l, &mut state);
            }
            at_start
        }).collect();
        let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        Code { lines, language, states, rows: (0, vec![]), widest }
    }

    /// The colours of one row, as ranges of its own text.
    fn colours(&self, (line, start, end): (usize, usize, usize), dark: bool) -> Vec<(u32, u32, Argb)> {
        let Some(language) = self.language else { return vec![] };
        let text = &self.lines[line];
        let mut state = self.states[line];
        let units = |a: usize, b: usize| text[a..b].encode_utf16().count() as u32;
        language.line(text, &mut state).into_iter().filter_map(|(a, b, token)| {
            let (a, b) = (a.max(start), b.min(end));
            (a < b).then(|| (units(start, a), units(a, b), draw::token_colour(token, dark)))
        }).collect()
    }
}

/// One thing to draw of a Markdown document, placed from its top left corner.
enum Piece {
    Text { at: Rect, layout: Rc<Layout>, links: Vec<(u32, u32, String)>, quiet: bool },
    Box { at: Rect, round: f32 },
    Code { at: Rect, code: Code },
}

pub struct Document {
    blocks: Vec<Block>,
    /// The width it was laid out for, the pieces and their height.
    laid: (f32, Vec<Piece>, f32),
}

impl Document {
    pub fn new(blocks: Vec<Block>) -> Document {
        Document { blocks, laid: (0., vec![], 0.) }
    }

    fn lay(&mut self, ui: &mut Ui, width: f32) {
        if self.laid.0 == width {
            return;
        }
        let mut pieces = vec![];
        let mut y = 16.;
        let text = |ui: &mut Ui, pieces: &mut Vec<Piece>, rich: &Rich, x: f32, y: f32, w: f32, size: f32, weight: i32, quiet: bool| -> f32 {
            let Ok(layout) = draw::rich(ui, &rich.text, &rich.spans, size, weight, w) else { return 0. };
            let h = layout.h;
            let links = rich.spans.iter().filter_map(|s| Some((s.start as u32, (s.end - s.start) as u32, s.link.clone()?))).collect();
            pieces.push(Piece::Text { at: rect(x, y, w, h), layout, links, quiet });
            h
        };
        for block in &self.blocks {
            match block {
                Block::Heading(level, rich) => {
                    let size = [26., 21., 18., 16., 14., 13.][*level as usize - 1];
                    y += 8. + text(ui, &mut pieces, rich, 0., y + 8., width, size, 600, false);
                    if *level <= 2 {
                        pieces.push(Piece::Box { at: rect(0., y + 4., width, 1.), round: 0. });
                        y += 5.;
                    }
                    y += 8.;
                }
                Block::Paragraph(rich) => y += text(ui, &mut pieces, rich, 0., y, width, 14., 400, false) + 10.,
                Block::Item(depth, marker, rich) => {
                    let x = 8. + *depth as f32 * 24.;
                    text(ui, &mut pieces, &Rich { text: marker.clone(), spans: vec![] }, x, y, 24., 14., 400, false);
                    y += text(ui, &mut pieces, rich, x + 24., y, width - x - 24., 14., 400, false) + 4.;
                }
                Block::Quote(rich) => {
                    let h = text(ui, &mut pieces, rich, 16., y, width - 16., 14., 400, true);
                    pieces.push(Piece::Box { at: rect(0., y, 4., h), round: 2. });
                    y += h + 10.;
                }
                Block::Code(language, lines) => {
                    let mut code = Code::new(lines.clone(), &format!("x.{}", match language.as_str() { "rust" => "rs", "python" => "py", "javascript" => "js", "typescript" => "ts", "shell" => "sh", "powershell" => "ps1", "csharp" | "c#" => "cs", "c++" => "cpp", l => l }));
                    let style = MONO;
                    let columns = ((width - 24.) / (ui.measure("0000000000", style) / 10.)) as usize;
                    code.rows = (columns, kind::rows(&code.lines, columns));
                    let h = code.rows.1.len() as f32 * style.line() + 16.;
                    pieces.push(Piece::Code { at: rect(0., y, width, h), code });
                    y += h + 12.;
                }
                Block::Table(rows) => {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                    let cell = width / columns as f32;
                    for (r, row) in rows.iter().enumerate() {
                        let mut h: f32 = 18.;
                        for (c, rich) in row.iter().enumerate() {
                            h = h.max(text(ui, &mut pieces, rich, c as f32 * cell + 6., y + 4., cell - 12., 13., if r == 0 { 600 } else { 400 }, false));
                        }
                        y += h + 8.;
                        pieces.push(Piece::Box { at: rect(0., y, width, 1.), round: 0. });
                        y += 1.;
                    }
                    y += 12.;
                }
                Block::Rule => {
                    pieces.push(Piece::Box { at: rect(0., y + 4., width, 2.), round: 1. });
                    y += 18.;
                }
            }
        }
        self.laid = (width, pieces, y + 8.);
    }
}

/// Where the picture or the page being looked at has been moved to.
#[derive(Default)]
pub struct Look {
    /// 1 shows it whole.
    pub zoom: f32,
    pub pan: (f32, f32),
    pub(super) grab: Option<((f32, f32), (f32, f32))>,
    /// Horizontal scroll of text that is not wrapped.
    pub(super) across: f32,
}

/// What showing needs besides the content itself.
pub struct Env<'a> {
    pub area: Rect,
    /// Identifies the file, so that scroll positions start afresh.
    pub id: Id,
    pub look: &'a mut Look,
    pub wrap: bool,
    pub font: f32,
    pub job: load::Job,
    pub player: Option<&'a Player>,
    /// A link was clicked.
    pub follow: Option<String>,
    /// A part of the folder was chosen.
    pub into: Option<String>,
    /// One of them has the focus.
    pub on_part: bool,
}

/// Dragging moves the picture or text; returns the press that started on the content.
fn drag(ui: &mut Ui, env: &mut Env, handle: Id) -> Option<((f32, f32), u32)> {
    match ui.event {
        Some(Ev::Press { id, at, clicks, .. }) if id == handle => {
            env.look.grab = Some((at, (env.look.pan.0 - env.look.across, env.look.pan.1)));
            return Some((at, clicks));
        }
        Some(Ev::Drag { id, at }) if id == handle => {
            if let Some((from, pan)) = env.look.grab {
                env.look.pan = (pan.0 + at.0 - from.0, pan.1 + at.1 - from.1);
                env.look.across = -env.look.pan.0;
            }
        }
        _ => {}
    }
    None
}

/// A picture of `natural` size in device-independent pixels: the wheel zooms around the pointer, a
/// drag moves it and a double click goes between whole and actual size.
fn zoomable(ui: &mut Ui, env: &mut Env, handle: Id, natural: (f32, f32)) -> Rect {
    let area = env.area;
    let whole = kind::fit(natural, (area.w, area.h));
    let actual = natural.0 / whole.0.max(1.);
    let centre = (area.cx(), area.cy());
    let at = |p: (f32, f32)| (p.0 - centre.0, p.1 - centre.1);
    let pressed = drag(ui, env, handle);
    let look = &mut *env.look;
    let turned = std::mem::take(&mut ui.spin);
    let mut to = look.zoom;
    if turned != 0. {
        to = (look.zoom * 1.1f32.powf(turned / 3.)).clamp(1., (actual * 8.).max(8.));
    }
    if let Some((p, 2)) = pressed {
        to = if look.zoom > 1.001 { 1. } else if actual > 1.001 { actual } else { 2. };
        look.pan = kind::zoom_at(look.pan, at(p), to / look.zoom);
        look.grab = None;
    } else if to != look.zoom {
        look.pan = kind::zoom_at(look.pan, at(ui.pointer()), to / look.zoom);
    }
    look.zoom = to;
    let shown = (whole.0 * look.zoom, whole.1 * look.zoom);
    look.pan = kind::clamp_pan(look.pan, shown, (area.w, area.h));
    rect(centre.0 + look.pan.0 - shown.0 / 2., centre.1 + look.pan.1 - shown.1 / 2., shown.0, shown.1)
}

fn time(seconds: f64) -> String {
    let s = seconds as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The bar under audio and video.
fn controls(ui: &mut Ui, bar: Rect, player: Option<&Player>) {
    let (at, length) = player.map_or((0., 0.), |p| p.times());
    let playing = player.is_some_and(|p| p.playing());
    let (play, mute, seek) = (ui.id("play"), ui.id("mute"), ui.id("seek"));
    let y = bar.cy() - 16.;
    ui.label = (tr("Play or pause", "Reproducir o pausar").into(), String::new());
    if ui.button(play, rect(bar.x + 8., y, 32., 32.), "", Some(if playing { '\u{E769}' } else { '\u{E768}' }), Kind::Subtle, true) && let Some(p) = player {
        p.toggle();
    }
    ui.label = (tr("Mute", "Silenciar").into(), String::new());
    if ui.button(mute, rect(bar.right() - 40., y, 32., 32.), "", Some(if player.is_some_and(|p| p.muted()) { '\u{E74F}' } else { '\u{E767}' }), Kind::Subtle, true) && let Some(p) = player {
        p.mute();
    }
    let shown = format!("{} / {}", time(at), time(length));
    let width = ui.measure(&shown, CAPTION);
    ui.say(&shown, CAPTION, bar.right() - 48. - width, bar.cy(), width + 1., ui.th.ink2);
    ui.label = (tr("Position", "Posición").into(), String::new());
    let track = rect(bar.x + 48., y, (bar.w - 112. - width).max(40.), 32.);
    if let Some(to) = ui.slider(seek, track, at.min(length), Span { min: 0., max: length.max(1.), step: 5. }, length > 0.) && let Some(p) = player {
        p.seek(to);
    }
    if playing {
        ui.wake_at(ui.now + 250.);
    }
}

fn centred_column(ui: &mut Ui, area: Rect, icon: Option<&Rc<Picture>>, lines: &[(String, Style, Argb)]) {
    let picture = icon.map(|p| (p, kind::fit((p.pixels.width as f32 / ui.scale, p.pixels.height as f32 / ui.scale), ((area.w - 48.).max(32.), (area.h * 0.55).max(32.)))));
    let height = picture.map_or(0., |p| p.1.1 + 20.) + lines.iter().map(|l| l.1.line() + 4.).sum::<f32>();
    let mut y = area.y + ((area.h - height) / 2.).max(8.);
    if let Some((p, (w, h))) = picture {
        draw::picture(ui, rect(area.cx() - w / 2., y, w, h), p);
        y += h + 20.;
    }
    for (text, style, ink) in lines {
        ui.centered(text, *style, rect(area.x + 16., y, area.w - 32., style.line()), *ink);
        y += style.line() + 4.;
    }
}

/// Where the video goes: above the controls.
pub fn video_area(area: Rect) -> Rect {
    rect(area.x, area.y, area.w, area.h - 48.)
}

/// Draws the content. `handle` is the node covering it, which receives presses.
/// `card` are the lines of the information card, the name first.
pub fn show(ui: &mut Ui, shown: &mut Shown, env: &mut Env, handle: Id, card: &[String]) {
    let area = env.area;
    let (ink, ink2) = (ui.th.ink, ui.th.ink2);
    match shown {
        Shown::Loading => centred_column(ui, area, None, &[(tr("Loading…", "Cargando…").into(), BODY, ink2)]),
        Shown::Card { icon, note, used } => {
            let mut lines: Vec<_> = card.iter().enumerate().map(|(i, l)| (l.clone(), if i == 0 { HEADING } else { BODY }, if i == 0 { ink } else { ink2 })).collect();
            lines.extend(note.lines().map(|l| (l.to_string(), BODY, ink2)));
            centred_column(ui, area, icon.as_ref(), &lines);
            // How full a drive is; the figures are written above.
            if let Some(used) = *used {
                let w = (area.w - 48.).min(420.);
                let bar = rect(area.x + (area.w - w) / 2., area.y + area.h - 40., w, 16.);
                ui.fill(bar, 8., ui.th.control_line);
                ui.fill(rect(bar.x, bar.y, (w * used).max(16.), 16.), 8., ui.th.accent);
            }
        }
        Shown::Folder { icon, note, parts, closed } => {
            const PART: f32 = 34.;
            let lines: Vec<&str> = card.iter().map(String::as_str).filter(|_| note.is_empty()).chain(note.lines()).collect();
            let mut y = area.y + 12.;
            if let Some(p) = icon {
                let (w, h) = kind::fit((p.pixels.width as f32, p.pixels.height as f32), (72., 72.));
                draw::picture(ui, rect(area.x + 20. + (72. - w) / 2., y + 4. + (72. - h) / 2., w, h), p);
            }
            for (i, line) in lines.iter().enumerate() {
                let (style, c) = if i == 0 { (STRONG, ink) } else { (CAPTION, ink2) };
                ui.say(line, style, area.x + 112., y + 10., area.w - 128., c);
                y += if i == 0 { 22. } else { 18. };
            }
            y = y.max(area.y + 92.) + 8.;
            if *closed {
                let text = tr("What Windows does not let you open is not counted.", "No se cuenta lo que Windows no te deja abrir.");
                y += ui.paragraph(text, CAPTION, area.x + 20., y, area.w - 40., ink2) + 8.;
            }
            let list = rect(area.x, y, area.w, (area.bottom() - y).max(0.));
            let most = parts.first().map_or(1, |p| p.bytes.max(1)) as f32;
            let group = id_of(env.id, "parts");
            ui.scroll_area(group, list, |ui, top| {
                let first = ((list.y - top) / PART).max(0.) as usize;
                for (i, p) in parts.iter().enumerate().skip(first.saturating_sub(1)).take((list.h / PART) as usize + 3) {
                    let r = rect(list.x + 12., top + i as f32 * PART, list.w - 28., PART);
                    let size = format!("{}{}", size_text(p.bytes), if p.done { "" } else { "…" });
                    let id = id_of(group, &p.name);
                    let st = ui.node(id, r, Role::ListItem(false), &format!("{}, {size}", p.name), true, group);
                    env.on_part |= st.focus;
                    let back = r.inset(0., 1.);
                    // How much it takes next to the largest one.
                    ui.fill(rect(back.x, back.y, back.w * p.bytes as f32 / most, back.h), 5., ui.th.accent.alpha(0.18));
                    if st.hover || st.press {
                        ui.fill(back, 5., if st.press { ui.th.press } else { ui.th.hover });
                    }
                    ui.icon(if p.folder { '\u{E8B7}' } else { '\u{E8A5}' }, 16., r.x + 20., r.cy(), if p.folder { Argb::rgb(0xE8B44C) } else { ui.th.ink2 });
                    let w = ui.measure(&size, BODY);
                    ui.say(&p.name, BODY, r.x + 40., r.cy(), (r.w - w - 64.).max(20.), ui.th.ink);
                    ui.say(&size, BODY, r.right() - 12. - w, r.cy(), w + 1., ui.th.ink2);
                    ui.ring(st, back.inset(3., 3.), 3.);
                    if ui.clicked(id) {
                        env.into = Some(p.name.clone());
                    }
                }
                parts.len() as f32 * PART + 8.
            });
        }
        Shown::Image { frames, size, at, next } => {
            if frames.len() > 1 {
                if ui.now >= *next {
                    *at = if *next == 0. { 0 } else { (*at + 1) % frames.len() };
                    *next = ui.now + frames[*at].1 as f64;
                }
                ui.wake_at(*next);
            }
            let natural = (size.0 as f32 / ui.scale, size.1 as f32 / ui.scale);
            let r = zoomable(ui, env, handle, natural);
            let frame = &frames[*at].0;
            ui.clipped(area, |ui| draw::picture(ui, r, frame));
        }
        Shown::Svg { data, size } => {
            let r = zoomable(ui, env, handle, *size);
            // Drawings are often black lines on nothing.
            ui.clipped(area, |ui| {
                ui.fill(r, 0., Argb::rgb(0xFFFFFF));
                draw::svg(ui, r, data, *size);
            });
        }
        Shown::Code(code) => {
            let style = Style { size: env.font, wrap: Wrap::No, ..MONO };
            let (line, column) = (style.line(), ui.measure("0000000000", style) / 10.);
            let gutter = code.lines.len().max(1).to_string().len() as f32 * column + 20.;
            let room = area.w - gutter - 16.;
            let columns = if env.wrap { (room / column) as usize } else { usize::MAX };
            if code.rows.0 != columns {
                code.rows = (columns, kind::rows(&code.lines, columns));
            }
            drag(ui, env, handle);
            let most = if env.wrap { 0. } else { (code.widest as f32 * column - room).max(0.) };
            env.look.across = env.look.across.clamp(0., most);
            let across = env.look.across;
            let dark = ui.th.dark;
            ui.fill(area, 0., ui.th.card);
            ui.scroll_area(id_of(env.id, "code"), area, |ui, top| {
                let first = ((area.y - top - 8.) / line).max(0.) as usize;
                let last = (first + (area.h / line) as usize + 2).min(code.rows.1.len());
                for i in first..last {
                    let row = code.rows.1[i];
                    let y = top + 8. + i as f32 * line;
                    if row.1 == 0 {
                        let number = (row.0 + 1).to_string();
                        let w = ui.measure(&number, style);
                        ui.say(&number, style, area.x + gutter - 12. - w, y + line / 2., w + 1., ui.th.ink3);
                    }
                    // A row may be a megabyte long: only what can be seen is laid out.
                    let text = &code.lines[row.0][row.1..row.2];
                    let skip = (across / column) as usize;
                    let start = text.char_indices().nth(skip).map_or(text.len(), |c| c.0);
                    let end = text[start..].char_indices().nth((room / column) as usize + 2).map_or(text.len(), |c| start + c.0);
                    if start < end {
                        let layout = ui.text.layout(&text[start..end], style, 1e6);
                        let at = rect(area.x + gutter + skip as f32 * column - across, y, layout.w, line);
                        let colours = code.colours((row.0, row.1 + start, row.1 + end), dark);
                        ui.clipped(rect(area.x + gutter, area.y, room + 16., area.h), |ui| draw::coloured(ui, at, layout, ui_ink(dark), colours));
                    }
                }
                code.rows.1.len() as f32 * line + 16.
            });
            if most > 0. {
                let track = area.w - 16.;
                let len = (room / (room + most) * track).max(32.);
                ui.fill(rect(area.x + 8. + across / most * (track - len), area.bottom() - 7., len, 4.), 2., ui.th.strong_line);
            }
        }
        Shown::Markdown(document) => {
            let width = (area.w - 48.).clamp(100., 900.);
            document.lay(ui, width);
            let press = drag(ui, env, handle);
            let x = area.x + (area.w - width) / 2.;
            let (dark, accent) = (ui.th.dark, ui.th.accent);
            let height = document.laid.2;
            ui.fill(area, 0., ui.th.card);
            ui.scroll_area(id_of(env.id, "markdown"), area, |ui, top| {
                for piece in &document.laid.1 {
                    let (Piece::Text { at, .. } | Piece::Box { at, .. } | Piece::Code { at, .. }) = piece;
                    let r = rect(x + at.x, top + at.y, at.w, at.h);
                    if r.bottom() < area.y || r.y > area.bottom() {
                        continue;
                    }
                    match piece {
                        Piece::Text { layout, links, quiet, .. } => {
                            if let Some((p, _)) = press
                                && r.has(p)
                                && let Some(at) = draw::position_at(layout, p.0 - r.x, p.1 - r.y)
                                && let Some(link) = links.iter().find(|l| (l.0..l.0 + l.1).contains(&at))
                            {
                                env.follow = Some(link.2.clone());
                            }
                            let colours = links.iter().map(|l| (l.0, l.1, accent)).collect();
                            let ink = if *quiet { ui.th.ink2 } else { ui.th.ink };
                            draw::coloured(ui, r, layout.clone(), ink, colours);
                        }
                        Piece::Box { round, .. } => ui.fill(r, *round, ui.th.strong_line),
                        Piece::Code { code, .. } => {
                            ui.fill(r, 6., ui.th.control);
                            for (i, &row) in code.rows.1.iter().enumerate() {
                                let y = r.y + 8. + i as f32 * MONO.line();
                                if y + MONO.line() < area.y || y > area.bottom() {
                                    continue;
                                }
                                let layout = ui.text.layout(&code.lines[row.0][row.1..row.2], MONO.wrap(Wrap::No), 1e6);
                                draw::coloured(ui, rect(r.x + 12., y, layout.w, MONO.line()), layout, ui_ink(dark), code.colours(row, dark));
                            }
                        }
                    }
                }
                height
            });
        }
        Shown::Pdf { document, sizes, pages } => {
            let room = (area.w - 32.).max(100.);
            let turned = std::mem::take(&mut ui.spin);
            if turned != 0. {
                env.look.zoom = (env.look.zoom * 1.1f32.powf(turned / 3.)).clamp(0.25, 4.);
            }
            drag(ui, env, handle);
            let widest = sizes.iter().map(|s| s.0).fold(1., f32::max);
            let k = (room / widest).min(1.5) * env.look.zoom;
            let most = (widest * k - room).max(0.) / 2.;
            env.look.pan.0 = env.look.pan.0.clamp(-most, most);
            let pan = env.look.pan.0;
            let scale = ui.scale;
            let job = &env.job;
            let mut wanted = HashSet::new();
            ui.scroll_area(id_of(env.id, "pdf"), area, |ui, top| {
                let mut y = 8.;
                for (i, size) in sizes.iter().enumerate() {
                    let (w, h) = (size.0 * k, size.1 * k);
                    let r = rect(area.cx() + pan - w / 2., top + y, w, h);
                    y += h + 8.;
                    if r.bottom() < area.y - area.h || r.y > area.bottom() + area.h {
                        continue;
                    }
                    wanted.insert(i);
                    let pixels = (w * scale).round() as u32;
                    let page = pages.entry(i).or_insert((0, None));
                    if page.0 != pixels {
                        page.0 = pixels;
                        let (job, document) = (job.clone(), document.clone());
                        std::thread::spawn(move || job.send(Found::Page(i, load::page(&document, i, pixels).ok())));
                    }
                    ui.fill(r, 0., Argb::rgb(0xFFFFFF));
                    if let Some(p) = &page.1 {
                        draw::picture(ui, r, p);
                    }
                }
                y
            });
            // Pages far away are forgotten, to be drawn again if they come back.
            pages.retain(|i, _| wanted.contains(i));
        }
        Shown::Audio { cover, tags } => {
            let mut lines = vec![(card.first().cloned().unwrap_or_default(), HEADING, ink)];
            lines.extend(tags.iter().map(|t| (t.clone(), BODY, ink2)));
            centred_column(ui, video_area(area), cover.as_ref(), &lines);
            controls(ui, rect(area.x, area.bottom() - 48., area.w, 48.), env.player);
        }
        Shown::Video => {
            ui.fill(video_area(area), 0., Argb::rgb(0));
            controls(ui, rect(area.x, area.bottom() - 48., area.w, 48.), env.player);
        }
        Shown::Archive { entries, all } => {
            let files = entries.iter().filter(|e| !e.folder);
            let (count, bytes) = files.fold((0, 0), |a, e| (a.0 + 1, a.1 + e.size));
            let mut head = format!("{}: {count} · {}: {} · {}", tr("Files", "Archivos"), tr("Folders", "Carpetas"), entries.len() - count, size_text(bytes));
            if !*all {
                head += tr(" · only the first ones are listed", " · solo se listan los primeros");
            }
            ui.say(&head, CAPTION, area.x + 16., area.y + 16., area.w - 32., ink2);
            let list = rect(area.x, area.y + 32., area.w, area.h - 32.);
            ui.scroll_area(id_of(env.id, "archive"), list, |ui, top| {
                let first = ((list.y - top) / 26.).max(0.) as usize;
                for (i, e) in entries.iter().enumerate().skip(first).take((list.h / 26.) as usize + 2) {
                    let cy = top + i as f32 * 26. + 13.;
                    let x = list.x + 24. + e.depth as f32 * 20.;
                    ui.icon(if e.folder { '\u{E8B7}' } else { '\u{E8A5}' }, 14., x, cy, if e.folder { Argb::rgb(0xE8B44C) } else { ui.th.ink2 });
                    ui.say(&e.name, BODY, x + 16., cy, (list.right() - x - 116.).max(20.), ui.th.ink);
                    if !e.folder {
                        let size = size_text(e.size);
                        let w = ui.measure(&size, CAPTION);
                        ui.say(&size, CAPTION, list.right() - 20. - w, cy, w + 1., ui.th.ink2);
                    }
                }
                entries.len() as f32 * 26. + 8.
            });
        }
        // The handler's window covers the area.
        Shown::Handler(_) => ui.fill(area, 0., Argb::rgb(0xFFFFFF)),
        Shown::Web { .. } => {}
    }
}

fn ui_ink(dark: bool) -> Argb {
    Argb::rgb(if dark { 0xD4D4D4 } else { 0x1E1E1E })
}
