//! The list of what was closed, in a process of its own as the other windows are. It gets what to show
//! through its input and answers with its exit code; neither goes through a file or a command line.
use super::history::{Closed, stem};
use crate::{app::{log_err, tr}, ui::{Ui, View, gfx::*, id_of, theme::{Mode, Theme}, window}};
use serde_json::{Value, json};
use std::{cell::Cell, io::{Read, Write}, path::Path, process::{Child, Command, Stdio}, rc::Rc};
use windows::{
    Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::{Result, w},
};

pub const FLAG: &str = "--reopen-list";
/// The exit code of a choice is this plus its number, away from those of a program that failed.
pub const CHOSEN: i32 = 1000;
const WIDTH: f32 = 420.;
const HEAD: f32 = 48.;
const ITEM: f32 = 52.;
const ICON: u32 = 32;

#[derive(Default)]
struct Row {
    id: u32,
    title: String,
    exe: String,
    aumid: String,
    folder: String,
    at: i64,
}

impl Row {
    fn pack(c: &Closed) -> Value {
        json!([c.id, c.title, c.exe, c.aumid, c.folder, c.at])
    }
    fn unpack(v: &Value) -> Row {
        let text = |i: usize| v[i].as_str().unwrap_or_default().to_string();
        Row { id: v[0].as_u64().unwrap_or(0) as u32, title: text(1), exe: text(2), aumid: text(3), folder: text(4), at: v[5].as_i64().unwrap_or(0) }
    }
}

/// Opens it with these, newest first.
pub fn spawn(closed: &[Closed], root: &Path, private: bool) -> std::io::Result<Child> {
    let text = Value::from(closed.iter().map(Row::pack).collect::<Vec<_>>()).to_string().into_bytes();
    let mut command = Command::new(std::env::current_exe()?);
    command.arg(FLAG).stdin(Stdio::piped());
    if private {
        command.arg("--settings-dir").arg(root);
    }
    let mut child = command.spawn()?;
    if let Some(mut input) = child.stdin.take() {
        // A pipe holds little, and the other end may take a moment to read.
        std::thread::spawn(move || input.write_all(&text));
    }
    Ok(child)
}

struct List {
    rows: Vec<Row>,
    icons: Vec<Option<Image>>,
    chosen: Rc<Cell<u32>>,
    focused: bool,
}

impl List {
    fn new(rows: Vec<Row>, chosen: Rc<Cell<u32>>) -> Self {
        let icons = rows.iter().map(|r| {
            let path = if r.folder.is_empty() { &r.exe } else { &r.folder };
            crate::workspaces::desktop::icon(path, &r.aumid, ICON as i32)
        }).collect();
        Self { rows, icons, chosen, focused: false }
    }
    fn size(&self) -> (f32, f32) {
        (WIDTH, HEAD + ITEM * self.rows.len().clamp(1, 8) as f32 + 12.)
    }
}

impl View for List {
    fn view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        ui.heading(tr("Reopen Window", "Reabrir ventana"), HEADING, 16., HEAD / 2., w - 32.);
        if self.rows.is_empty() {
            ui.paragraph(tr("No window has been closed yet.", "Todavía no se ha cerrado ninguna ventana."), BODY, 16., HEAD + 8., w - 32., ui.th.ink2);
        }
        let (group, now) = (id_of(5, "closed"), crate::workspaces::editor::now());
        if !std::mem::replace(&mut self.focused, true) && let Some(first) = self.rows.first() {
            ui.set_focus(id_of(group, first.id), true);
            ui.wake_at(ui.now);
        }
        let mut picked = None;
        let (rows, icons) = (&self.rows, &self.icons);
        ui.scroll_area(id_of(5, "list"), rect(0., HEAD, w, h - HEAD - 4.), |ui, mut y| {
            for (row, icon) in rows.iter().zip(icons) {
                let r = rect(8., y, w - 16., ITEM);
                y += ITEM;
                let program = if row.folder.is_empty() { stem(&row.exe) } else { tr("File Explorer", "Explorador de archivos").to_string() };
                let detail = format!("{program} · {}", crate::workspaces::editor::when(Some(row.at), now));
                ui.label = (row.title.clone(), detail.clone());
                if ui.list_item(id_of(group, row.id), r, None, "", false, group) {
                    picked = Some(row.id);
                }
                ui.label = Default::default();
                match icon {
                    Some(image) => ui.image(rect(r.x + 10., r.cy() - 12., 24., 24.), image),
                    None => ui.icon('\u{E737}', 20., r.x + 22., r.cy(), ui.th.ink2),
                }
                ui.say(&row.title, BODY, r.x + 44., r.cy() - 9., r.w - 54., ui.th.ink);
                ui.say(&detail, CAPTION, r.x + 44., r.cy() + 11., r.w - 54., ui.th.ink2);
            }
            y
        });
        if let Some(id) = picked {
            self.chosen.set(id);
            ui.close = true;
        }
        ui.close |= ui.shortcut(VK_ESCAPE, false);
    }
}

/// The window process: ends with the code of what was chosen.
pub fn run(icon: HICON) -> Result<()> {
    let mut text = vec![];
    log_err("read the closed windows", std::io::stdin().read_to_end(&mut text).map(drop));
    let rows = serde_json::from_slice::<Value>(&text).unwrap_or_default().as_array().into_iter().flatten().map(Row::unpack).collect();
    let chosen = Rc::new(Cell::new(0));
    let view = List::new(rows, chosen.clone());
    let (size, at) = (view.size(), crate::sys::cursor());
    let options = window::Options {
        class: w!("ToysRust.Reopen"),
        title: tr("Reopen Window", "Reabrir ventana").into(),
        size,
        min: size,
        icon,
        flyout: Some(RECT { left: at.x, top: at.y, right: at.x, bottom: at.y }),
        hidden: false,
        signal: None,
        on_signal: |_| {},
    };
    window::run(options, Theme::load(Mode::System), Box::new(view))?;
    if chosen.get() != 0 {
        std::process::exit(CHOSEN + chosen.get() as i32);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Row> {
        let now = crate::workspaces::editor::now();
        let row = |id, title: &str, exe: &str, folder: &str, ago| Row { id, title: title.into(), exe: exe.into(), folder: folder.into(), at: now - ago, ..Default::default() };
        vec![
            row(3, "Notes.txt - Notepad", r"C:\Windows\System32\notepad.exe", "", 20),
            row(2, "Windows", r"C:\Windows\explorer.exe", r"C:\Windows", 400),
            row(1, "A document with a very long name that does not fit in one line of the list - Paint", r"C:\Windows\System32\mspaint.exe", "", 7300),
        ]
    }

    #[test]
    fn the_keyboard_and_the_mouse_choose_and_esc_leaves() {
        let open = || {
            let chosen = Rc::new(Cell::new(0));
            let mut list = List::new(rows(), chosen.clone());
            let mut ui = Ui::new(Theme::load(Mode::Light)).unwrap();
            (ui.size, ui.active_window) = (list.size(), true);
            ui.pass(&mut list);
            ui.pass(&mut list);
            (ui, list, chosen)
        };
        let (mut ui, mut list, chosen) = open();
        ui.key(&mut list, VK_RETURN.0, Default::default());
        assert!(chosen.get() == 3 && ui.close, "the newest is chosen from the start");
        let (mut ui, mut list, chosen) = open();
        ui.key(&mut list, VK_DOWN.0, Default::default());
        ui.key(&mut list, VK_RETURN.0, Default::default());
        assert_eq!(chosen.get(), 2);
        let (mut ui, mut list, chosen) = open();
        ui.click(&mut list, id_of(id_of(5, "closed"), 1u32));
        assert_eq!(chosen.get(), 1);
        let (mut ui, mut list, chosen) = open();
        ui.key(&mut list, VK_ESCAPE.0, Default::default());
        assert!(chosen.get() == 0 && ui.close);
    }

    #[test]
    fn what_is_sent_to_the_window_arrives() {
        let c = Closed { id: 7, title: "a \"b\"".into(), exe: r"C:\a.exe".into(), aumid: "x!App".into(), folder: r"C:\d".into(), at: 5, line: "secret".into(), ..Default::default() };
        let sent = Row::pack(&c).to_string();
        let r = Row::unpack(&serde_json::from_str(&sent).unwrap());
        assert!((r.id, r.title, r.exe, r.aumid, r.folder, r.at) == (c.id, c.title, c.exe, c.aumid, c.folder, c.at) && !sent.contains("secret"));
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn reopen_windows() {
        use crate::settings_ui::tests::capture::shot;
        for suffix in ["", "-light"] {
            let size = List::new(rows(), Default::default()).size();
            shot(&format!("reopen-list{suffix}"), size, false, || Box::new(List::new(rows(), Default::default())));
            let size = List::new(vec![], Default::default()).size();
            shot(&format!("reopen-empty{suffix}"), size, false, || Box::new(List::new(vec![], Default::default())));
        }
    }
}
