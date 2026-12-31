//! `workspaces.json` as PowerToys writes it. Unknown fields are kept.
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub title: String,
    pub path: String,
    pub package_full_name: String,
    pub aumid: String,
    pub pwa_app_id: String,
    pub args: String,
    pub version: String,
    pub elevated: bool,
    pub can_elevate: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub position: Rect,
    pub monitor: u32,
    /// The virtual desktop it opens on, from 1; 0 for the one in use. Ours, not PowerToys'.
    pub desktop: u32,
    pub raw: Map<String, Value>,
}

/// More virtual desktops than this are not made for a file that asks for them.
pub const MOST_DESKTOPS: u32 = 20;
const DESKTOP: &str = "virtual-desktop";

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Monitor {
    pub id: String,
    pub instance_id: String,
    pub number: u32,
    pub dpi: u32,
    /// In physical pixels.
    pub aware: Rect,
    /// As seen by a program that knows nothing about scaling.
    pub unaware: Rect,
    pub raw: Map<String, Value>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub created: i64,
    pub last_launched: Option<i64>,
    pub shortcut: bool,
    pub move_existing: bool,
    pub monitors: Vec<Monitor>,
    pub apps: Vec<App>,
    pub raw: Map<String, Value>,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_string)
}
fn flag(v: &Value, key: &str) -> Option<bool> {
    v.get(key)?.as_bool()
}
fn number(v: &Value, key: &str) -> Option<i64> {
    let n = v.get(key)?;
    n.as_i64().or_else(|| n.as_f64().map(|f| f as i64))
}
/// Missing is `default`, present with the wrong type fails, as in PowerToys.
fn optional<T>(v: &Value, key: &str, get: fn(&Value, &str) -> Option<T>, default: T) -> Option<T> {
    if v.get(key).is_none() { Some(default) } else { get(v, key) }
}

impl App {
    pub fn parse(v: &Value) -> Option<App> {
        let position = match v.get("position") {
            None => Rect::default(),
            Some(p) if p.is_object() => {
                let n = |k| optional(p, k, number, 0).map(|n| n as i32);
                Rect { x: n("X")?, y: n("Y")?, width: n("width")?, height: n("height")? }
            }
            Some(_) => return None,
        };
        Some(App {
            id: optional(v, "id", text, String::new())?,
            name: optional(v, "application", text, String::new())?,
            title: text(v, "title")?,
            path: text(v, "application-path")?,
            package_full_name: optional(v, "package-full-name", text, String::new())?,
            aumid: optional(v, "app-user-model-id", text, String::new())?,
            pwa_app_id: optional(v, "pwa-app-id", text, String::new())?,
            args: text(v, "command-line-arguments")?,
            version: optional(v, "version", text, String::new())?,
            elevated: optional(v, "is-elevated", flag, false)?,
            can_elevate: optional(v, "can-launch-elevated", flag, false)?,
            minimized: flag(v, "minimized")?,
            maximized: flag(v, "maximized")?,
            position,
            monitor: number(v, "monitor")? as u32,
            desktop: number(v, DESKTOP).unwrap_or(0).clamp(0, MOST_DESKTOPS as i64) as u32,
            raw: v.as_object()?.clone(),
        })
    }

    pub fn to_value(&self) -> Value {
        let mut v = Value::Object(self.raw.clone());
        let p = self.position;
        for (k, x) in [
            ("id", json!(self.id)),
            ("application", json!(self.name)),
            ("application-path", json!(self.path)),
            ("title", json!(self.title)),
            ("package-full-name", json!(self.package_full_name)),
            ("app-user-model-id", json!(self.aumid)),
            ("pwa-app-id", json!(self.pwa_app_id)),
            ("command-line-arguments", json!(self.args)),
            ("is-elevated", json!(self.elevated)),
            ("can-launch-elevated", json!(self.can_elevate)),
            ("minimized", json!(self.minimized)),
            ("maximized", json!(self.maximized)),
            ("position", json!({"X": p.x, "Y": p.y, "width": p.width, "height": p.height})),
            ("monitor", json!(self.monitor)),
            ("version", json!(self.version)),
        ] {
            v[k] = x;
        }
        if self.desktop > 0 {
            v[DESKTOP] = json!(self.desktop);
        } else if let Some(o) = v.as_object_mut() {
            o.remove(DESKTOP);
        }
        v
    }
}

impl Rect {
    fn parse_monitor(v: &Value) -> Option<Rect> {
        let n = |k| number(v, k).map(|n| n as i32);
        Some(Rect { x: n("left")?, y: n("top")?, width: n("width")?, height: n("height")? })
    }
    fn monitor_value(self) -> Value {
        json!({"top": self.y, "left": self.x, "width": self.width, "height": self.height})
    }
}

impl Monitor {
    pub fn parse(v: &Value) -> Option<Monitor> {
        Some(Monitor {
            id: text(v, "id")?,
            instance_id: text(v, "instance-id")?,
            number: number(v, "monitor-number")? as u32,
            dpi: number(v, "dpi")? as u32,
            aware: Rect::parse_monitor(v.get("monitor-rect-dpi-aware")?)?,
            unaware: Rect::parse_monitor(v.get("monitor-rect-dpi-unaware")?)?,
            raw: v.as_object()?.clone(),
        })
    }
    pub fn to_value(&self) -> Value {
        let mut v = Value::Object(self.raw.clone());
        for (k, x) in [
            ("id", json!(self.id)),
            ("instance-id", json!(self.instance_id)),
            ("monitor-number", json!(self.number)),
            ("dpi", json!(self.dpi)),
            ("monitor-rect-dpi-aware", self.aware.monitor_value()),
            ("monitor-rect-dpi-unaware", self.unaware.monitor_value()),
        ] {
            v[k] = x;
        }
        v
    }
}

impl Workspace {
    pub fn parse(v: &Value) -> Option<Workspace> {
        Some(Workspace {
            id: text(v, "id")?,
            name: text(v, "name")?,
            created: number(v, "creation-time")?,
            last_launched: if v.get("last-launched-time").is_some() { Some(number(v, "last-launched-time")?) } else { None },
            shortcut: optional(v, "is-shortcut-needed", flag, false)?,
            move_existing: optional(v, "move-existing-windows", flag, false)?,
            apps: v.get("applications")?.as_array()?.iter().map(App::parse).collect::<Option<_>>()?,
            monitors: v.get("monitor-configuration")?.as_array()?.iter().map(Monitor::parse).collect::<Option<_>>()?,
            raw: v.as_object()?.clone(),
        })
    }

    pub fn to_value(&self) -> Value {
        let mut v = Value::Object(self.raw.clone());
        for (k, x) in [
            ("id", json!(self.id)),
            ("name", json!(self.name)),
            ("creation-time", json!(self.created)),
            ("is-shortcut-needed", json!(self.shortcut)),
            ("move-existing-windows", json!(self.move_existing)),
            ("monitor-configuration", self.monitors.iter().map(Monitor::to_value).collect()),
            ("applications", self.apps.iter().map(App::to_value).collect()),
        ] {
            v[k] = x;
        }
        if let Some(t) = self.last_launched {
            v["last-launched-time"] = json!(t);
        }
        v
    }

    /// Some application was on a monitor the file does not describe.
    pub fn unresolved(&self) -> bool {
        self.apps.iter().any(|a| !self.monitors.iter().any(|m| m.number == a.monitor))
    }
}

/// Ids are compared without case, with or without braces.
pub fn same_id(a: &str, b: &str) -> bool {
    a.trim_matches(['{', '}']).eq_ignore_ascii_case(b.trim_matches(['{', '}']))
}

/// The files under PowerToys' settings folder.
#[derive(Clone)]
pub struct Files {
    pub dir: PathBuf,
}

impl Files {
    pub fn new(root: &Path) -> Files {
        Files { dir: root.join(super::KEY) }
    }
    pub fn workspaces(&self) -> PathBuf {
        self.dir.join("workspaces.json")
    }
    /// Where PowerToys leaves a workspace that is not saved yet.
    pub fn draft(&self, token: Option<&str>) -> PathBuf {
        self.dir.join(match token {
            Some(t) => format!("temp-workspaces.json.{t}"),
            None => "temp-workspaces.json".into(),
        })
    }

    /// The whole document. No file is an empty list; a file that cannot be understood is an error,
    /// so that it is never written over.
    fn document(&self) -> io::Result<Value> {
        let v = crate::settings::Store::read(&self.workspaces())?;
        if v.is_null() {
            return Ok(json!({ "workspaces": [] }));
        }
        let fine = v["workspaces"].as_array().is_some_and(|l| l.iter().all(|w| Workspace::parse(w).is_some()));
        if fine { Ok(v) } else { Err(io::Error::other("workspaces.json is not understood")) }
    }

    pub fn load(&self) -> io::Result<Vec<Workspace>> {
        Ok(self.document()?["workspaces"].as_array().into_iter().flatten().filter_map(Workspace::parse).collect())
    }

    /// Reads, changes and writes the file while holding PowerToys' lock on it.
    pub fn update(&self, f: impl FnOnce(&mut Vec<Value>)) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let _lock = lock(&self.dir.join("workspaces.json.lock"))?;
        let mut doc = self.document()?;
        f(doc["workspaces"].as_array_mut().ok_or_else(|| io::Error::other("no list"))?);
        crate::settings::Store::write(&self.workspaces(), &doc)
    }

    /// Replaces the workspace with the same id, or adds it.
    pub fn save(&self, w: &Workspace) -> io::Result<()> {
        self.update(|list| match list.iter_mut().find(|v| same_id(v["id"].as_str().unwrap_or(""), &w.id)) {
            Some(old) => {
                let mut new = w.to_value();
                // A launch may have happened since it was read.
                let before = number(old, "last-launched-time");
                if before > w.last_launched {
                    new["last-launched-time"] = json!(before);
                }
                *old = new;
            }
            None => list.push(w.to_value()),
        })
    }

    pub fn delete(&self, id: &str) -> io::Result<()> {
        self.update(|list| list.retain(|v| !same_id(v["id"].as_str().unwrap_or(""), id)))
    }

    pub fn set_launched(&self, id: &str, at: i64) -> io::Result<()> {
        self.update(|list| {
            if let Some(v) = list.iter_mut().find(|v| same_id(v["id"].as_str().unwrap_or(""), id)) {
                v["last-launched-time"] = json!(at);
            }
        })
    }

    pub fn read_draft(&self, token: Option<&str>) -> Option<Workspace> {
        Workspace::parse(&crate::settings::Store::read(&self.draft(token)).ok()?)
    }
    pub fn write_draft(&self, token: Option<&str>, w: &Workspace) -> io::Result<()> {
        crate::settings::Store::write(&self.draft(token), &w.to_value())
    }

    /// The workspace to launch: the saved one, or the unsaved one PowerToys left aside.
    pub fn find(&self, id: &str, token: Option<&str>) -> io::Result<Option<Workspace>> {
        if token.is_some() {
            return Ok(self.read_draft(token).filter(|w| same_id(&w.id, id)));
        }
        if let Some(w) = self.load()?.into_iter().find(|w| same_id(&w.id, id)) {
            return Ok(Some(w));
        }
        Ok(self.read_draft(None).filter(|w| same_id(&w.id, id)))
    }
}

#[cfg(windows)]
fn lock(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARING_VIOLATION: i32 = 32;
    let start = std::time::Instant::now();
    loop {
        // PowerToys opens it sharing nothing.
        match fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path) {
            Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) && start.elapsed().as_secs() < 2 => std::thread::sleep(std::time::Duration::from_millis(20)),
            other => return other,
        }
    }
}
#[cfg(not(windows))]
fn lock(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new().write(true).create(true).truncate(false).open(path)
}
