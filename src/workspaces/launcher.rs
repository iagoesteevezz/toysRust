//! The launcher process: a small window with the progress while a thread of its own starts the
//! applications and places their windows.
use super::{arrange::{self, Launch, Placement, Screen, State, System, Window}, data::*, desktop};
use crate::{
    app::{log_err, tr},
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

pub(super) enum Message {
    States(Vec<State>),
    /// Whether to run an unsigned program as administrator.
    Approve(String, mpsc::Sender<bool>),
    Done,
}

struct Real {
    desktop: desktop::Desktop,
    send: mpsc::Sender<Message>,
    wake: isize,
    cancel: Arc<AtomicBool>,
    clock: Instant,
}

impl Real {
    fn post(&self, m: Message) {
        if self.send.send(m).is_ok() {
            let _ = unsafe { SetEvent(HANDLE(self.wake as *mut _)) };
        }
    }
}

impl System for Real {
    fn windows(&mut self) -> Vec<Window> {
        self.desktop.windows(false)
    }
    fn screens(&mut self) -> Vec<Screen> {
        desktop::displays().iter().map(|d| d.screen).collect()
    }
    fn place(&mut self, w: isize, app: &App, to: Placement) -> bool {
        desktop::place(HWND(w as *mut _), app, to)
    }
    fn desktop(&mut self) -> u32 {
        desktop::desktops().0 as u32 + 1
    }
    fn go_to(&mut self, to: u32) -> bool {
        desktop::go_to(to)
    }
    fn start(&mut self, app: &App) -> Launch {
        let approve = |path: &str| {
            let (yes, answer) = mpsc::channel();
            self.post(Message::Approve(path.into(), yes));
            // A window that was closed cannot ask: then it does not run.
            answer.recv().unwrap_or(false)
        };
        let result = desktop::start(app, &approve);
        if let Launch::Failed(e) = &result {
            log_err("launch", Err::<(), _>(format!("{}: {e}", app.name)));
        }
        result
    }
    fn now(&mut self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }
    fn wait(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    fn canceled(&mut self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    fn report(&mut self, states: &[State]) {
        self.post(Message::States(states.to_vec()));
    }
}

pub(super) struct Progress {
    apps: Vec<App>,
    states: Vec<State>,
    ask: Option<(String, mpsc::Sender<bool>)>,
    fresh: bool,
    receive: mpsc::Receiver<Message>,
    cancel: Arc<AtomicBool>,
    done: bool,
    icons: HashMap<usize, Option<Image>>,
}

impl Progress {
    pub(super) fn new(w: &Workspace, receive: mpsc::Receiver<Message>, cancel: Arc<AtomicBool>) -> Progress {
        Progress { apps: w.apps.clone(), states: vec![State::Waiting; w.apps.len()], ask: None, fresh: false, receive, cancel, done: false, icons: HashMap::new() }
    }

    fn collect(&mut self) {
        while let Ok(m) = self.receive.try_recv() {
            match m {
                Message::States(s) => self.states = s,
                Message::Approve(path, reply) => {
                    self.ask = Some((path, reply));
                    self.fresh = true;
                }
                Message::Done => self.done = true,
            }
        }
    }

    fn answer(&mut self, run: bool) {
        if let Some((_, reply)) = self.ask.take() {
            let _ = reply.send(run);
        }
    }
}

fn state_text(s: State) -> &'static str {
    match s {
        State::Waiting => tr("Waiting", "En espera"),
        State::Launched => tr("Launched, waiting for its window", "Iniciada, esperando su ventana"),
        State::Moved => tr("In place", "En su sitio"),
        State::Failed => tr("Failed", "Error"),
        State::Canceled => tr("Canceled", "Cancelada"),
        State::Skipped => tr("Skipped", "Omitida"),
    }
}

impl View for Progress {
    fn view(&mut self, ui: &mut Ui) {
        self.collect();
        let (w, h) = ui.size;
        ui.icon('\u{E737}', 16., 24., window::CAPTION / 2., ui.th.accent);
        ui.say("Workspaces", STRONG, 42., window::CAPTION / 2., w - 200., ui.th.ink);
        ui.caption_buttons();
        let y = window::CAPTION + 4.;
        let area = rect(16., y, w - 32., h - y - 56.);
        let spin = (ui.now / 100.) as usize % 8;
        let apps = std::mem::take(&mut self.apps);
        ui.scroll_area(id_of(1, "apps"), area, |ui, top| {
            let mut y = top;
            for (i, app) in apps.iter().enumerate() {
                let r = rect(area.x, y, area.w - 10., 36.);
                ui.node(id_of(1, ("app", i)), r, Role::Text, &format!("{}: {}", app.name, state_text(self.states[i])), true, 0);
                if let Some(icon) = self.icons.entry(i).or_insert_with(|| desktop::icon(&app.path, &app.aumid, 32)) {
                    ui.image(rect(r.x + 4., r.cy() - 10., 20., 20.), icon);
                }
                let room = if matches!(self.states[i], State::Canceled | State::Skipped) { 132. } else { 66. };
                ui.say(&app.name, BODY, r.x + 34., r.cy(), r.w - room, ui.th.ink);
                let at = (r.right() - 14., r.cy());
                match self.states[i] {
                    State::Moved => ui.icon('\u{F78C}', 20., at.0, at.1, ui.th.good),
                    State::Failed => ui.icon('\u{EF2C}', 20., at.0, at.1, ui.th.danger),
                    State::Canceled | State::Skipped => {
                        ui.say(state_text(self.states[i]), CAPTION, r.right() - 92., r.cy(), 92., ui.th.ink2);
                    }
                    // A ring of dots, the brightest going round.
                    _ => {
                        for k in 0..8 {
                            let a = k as f32 * std::f32::consts::FRAC_PI_4;
                            let fade = 1. - ((spin + 8 - k) % 8) as f32 / 9.;
                            ui.fill(rect(at.0 + 7. * a.cos() - 1.5, at.1 + 7. * a.sin() - 1.5, 3., 3.), 1.5, ui.th.accent.alpha(if ui.motion { fade } else { 0.6 }));
                        }
                    }
                }
                y += 40.;
            }
            y
        });
        self.apps = apps;
        if ui.motion && self.states.iter().any(|s| !s.finished()) {
            ui.wake_at(ui.now + 100.);
        }
        let bw = (w - 40.) / 2.;
        if ui.button(id_of(1, "dismiss"), rect(16., h - 44., bw, ROW), tr("Dismiss", "Descartar"), None, Kind::Accent, true) {
            // The launch goes on without the window.
            self.answer(false);
            ui.close = true;
        }
        if ui.button(id_of(1, "cancel"), rect(24. + bw, h - 44., bw, ROW), tr("Cancel launch", "Cancelar el inicio"), None, Kind::Standard, !self.done) {
            self.cancel.store(true, Ordering::Relaxed);
            self.answer(false);
        }
        if let Some((path, _)) = &self.ask {
            let text = format!("{}\n\n{path}", tr("This program is not signed by a trusted publisher. Run it as administrator?", "Este programa no está firmado por un editor de confianza. ¿Ejecutarlo como administrador?"));
            let owner = id_of(1, "approve");
            if std::mem::take(&mut self.fresh) {
                ui.open(owner, false);
            }
            let height = ui.paragraph_height(&text, BODY, (w - 80.).min(372.));
            let buttons = [(tr("Run", "Ejecutar"), Kind::Standard, true), (tr("Skip", "Omitir"), Kind::Accent, true)];
            let hit = ui.dialog(owner, tr("Unverified program", "Programa sin verificar"), 420., height + 8., &buttons, |ui, r| {
                ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
            });
            if hit.is_some() || !ui.is_open(owner) {
                ui.close_popup();
                self.answer(hit == Some(0));
            }
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        if let Notice::Signal = n {
            self.collect();
            ui.close |= self.done;
        }
    }
}

/// Runs a workspace to the end, telling the window about it.
fn work(root: PathBuf, mut w: Workspace, send: mpsc::Sender<Message>, wake: isize, cancel: Arc<AtomicBool>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let files = Files::new(&root);
    let mut real = Real { desktop: desktop::Desktop::new(), send, wake, cancel, clock: Instant::now() };
    let saved = files.load().is_ok_and(|l| l.iter().any(|s| same_id(&s.id, &w.id)));
    if arrange::update_packages(&mut w, &real.desktop.list) && saved {
        log_err("save the workspace", files.save(&w));
    }
    arrange::launch(&w, &mut real);
    if saved {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        log_err("save the launch time", files.set_launched(&w.id, now));
    }
    real.post(Message::Done);
}

fn warn(text: &str) {
    let text = crate::sys::wide(text);
    unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Workspaces"), crate::sys::reading() | MB_ICONERROR) };
}

/// `--launch-workspace ID [invoke point] [--editor-draft=TOKEN]`: what follows the flag.
pub fn parse_args(args: &[String]) -> Option<(String, Option<String>)> {
    let id = args.iter().find(|a| {
        let bare = a.trim_start_matches('{').trim_end_matches('}');
        bare.len() == 36 && bare.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    })?;
    let token = args.iter().find_map(|a| a.strip_prefix("--editor-draft=")).filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit() || b"{}-".contains(&b)));
    Some((id.clone(), token.map(str::to_string)))
}

pub fn run(args: &[String], root: &Path, private: bool, icon: HICON) -> Result<()> {
    let Some((id, token)) = parse_args(args) else {
        warn(tr("The workspace to launch is missing.", "Falta el espacio de trabajo que iniciar."));
        return Ok(());
    };
    if crate::gpo::modules()[crate::modules::index_of(super::KEY)] == Some(false) {
        return Ok(());
    }
    let w = match Files::new(root).find(&id, token.as_deref()) {
        Ok(Some(w)) => w,
        Ok(None) => {
            warn(&format!("{} {id}", tr("Workspace not found:", "No se encuentra el espacio de trabajo:")));
            return Ok(());
        }
        Err(e) => {
            log_err("read workspaces.json", Err::<(), _>(&e));
            warn(&format!("workspaces.json: {e}"));
            return Ok(());
        }
    };
    // One launch at a time, or they would fight over the windows.
    let name = if private { w!("Local\\ToysRust.WorkspacesLaunch-private") } else { w!("Local\\ToysRust.WorkspacesLaunch") };
    let mutex = unsafe { CreateMutexW(None, true, name) }?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let _ = unsafe { CloseHandle(mutex) };
        return Ok(());
    }
    let wake = unsafe { CreateEventW(None, false, false, None) }?;
    let (send, receive) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let view = Progress::new(&w, receive, cancel.clone());
    let (root, handle) = (root.to_path_buf(), wake.0 as isize);
    let worker = std::thread::spawn(move || work(root, w, send, handle, cancel));
    fn again(_: HANDLE) {}
    let class = if private { w!("ToysRust.WorkspacesLauncher-private") } else { w!("ToysRust.WorkspacesLauncher") };
    let options = window::Options { class, title: "Workspaces".into(), size: (360., 440.), min: (300., 260.), icon, flyout: None, hidden: false, signal: Some(wake), on_signal: again };
    let shown = window::run(options, Theme::load(Mode::System), Box::new(view));
    let _ = worker.join();
    let _ = unsafe { CloseHandle(mutex) };
    shown
}
