//! What Command Palette's built-in extensions keep in files of their own: their options, as text, and
//! the calculator's history.
use crate::{logic::format_iso, run::{OptKind, PLUGINS, PluginId, Spec}, settings::Store};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The options of an extension that Run's plugin also has: (key in Run, key in the palette).
pub struct Extension {
    pub provider: &'static str,
    pub plugin: PluginId,
    /// Start of the file's name and of its keys.
    file: &'static str,
    keys: &'static [(&'static str, &'static str)],
}

pub const EXTENSIONS: &[Extension] = &[
    Extension { provider: "com.microsoft.cmdpal.builtin.calculator", plugin: PluginId::Calculator, file: "calculator", keys: &[("InputUseEnglishFormat", "InputUseEnglishFormat"), ("OutputUseEnglishFormat", "OutputUseEnglishFormat"), ("TrigMode", "TrigUnit")] },
    Extension { provider: "com.microsoft.cmdpal.builtin.run", plugin: PluginId::Shell, file: "shell", keys: &[("ShellCommandExecution", "ShellCommandExecution"), ("LeaveShellOpen", "LeaveShellOpen")] },
    Extension {
        provider: "WindowWalker",
        plugin: PluginId::WindowWalker,
        file: "windowWalker",
        keys: &[
            ("ResultsFromVisibleDesktopOnly", "ResultsFromVisibleDesktopOnly"),
            ("SubtitleShowPid", "SubtitleShowPid"),
            ("SubtitleShowDesktopName", "SubtitleShowDesktopName"),
            ("ConfirmKillProcess", "ConfirmKillProcess"),
            ("KillProcessTree", "KillProcessTree"),
            ("OpenAfterKillAndClose", "KeepOpenAfterKillAndClose"),
            ("HideKillProcessOnElevatedProcesses", "HideKillProcessOnElevatedProcesses"),
        ],
    },
    Extension { provider: "com.microsoft.cmdpal.builtin.datetime", plugin: PluginId::TimeDate, file: "timeDate", keys: &[("TimeWithSeconds", "TimeWithSecond"), ("DateWithWeekday", "DateWithWeekday"), ("CalendarFirstWeekRule", "FirstWeekOfYear"), ("FirstDayOfWeek", "FirstDayOfWeek"), ("CustomFormats", "CustomFormats")] },
    Extension { provider: "AllApps", plugin: PluginId::Program, file: "apps", keys: &[("EnablePathEnvironmentVariableSource", "EnablePathEnvironmentVariableSource")] },
    // Ours: PowerToys has no options for it.
    Extension { provider: "Files", plugin: PluginId::Indexer, file: "toysrust.files", keys: &[("UseEverything", "UseEverything")] },
    Extension { provider: "WindowsTerminalProfiles", plugin: PluginId::Terminal, file: "wt", keys: &[("ShowHiddenProfiles", "ShowHiddenProfiles"), ("OpenNewTab", "OpenNewTab"), ("OpenQuake", "OpenQuake")] },
];

impl Extension {
    pub fn path(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.settings.json", self.file))
    }
    pub fn spec(&self) -> &'static Spec {
        PLUGINS.iter().find(|p| p.id == self.plugin).expect("every plugin has its place in the list")
    }
    /// The name of one of Run's options in the file.
    pub fn key(&self, run: &str) -> Option<String> {
        self.keys.iter().find(|k| k.0 == run).map(|k| format!("{}.{}", self.file, k.1))
    }
    /// The options of its file as Run's settings write them.
    fn read(&self, doc: &Value) -> Value {
        let mut out = vec![];
        for o in self.spec().options {
            let Some(v) = self.key(o.key).map(|k| &doc[k]).filter(|v| !v.is_null()) else { continue };
            let word = v.as_str().map_or_else(|| v.to_string(), String::from);
            let (field, v) = match o.kind {
                OptKind::Switch(_) => ("Value", json!(word == "true")),
                OptKind::Choice(..) => ("ComboBoxValue", word.parse::<i64>().map_or(Value::Null, |n| json!(n))),
                OptKind::Lines => ("TextValue", json!(word)),
            };
            out.push(json!({"Key": o.key, field: v}));
        }
        json!({"Id": self.spec().guid, "AdditionalOptions": out})
    }
}

/// Run's settings with the options of the palette's extensions.
pub fn load(dir: &Path) -> Value {
    json!({"plugins": EXTENSIONS.iter().map(|e| e.read(&Store::read(&e.path(dir)).unwrap_or_default())).collect::<Vec<_>>()})
}

// ---- the calculator's history --------------------------------------------------

pub fn sums_path(dir: &Path) -> PathBuf {
    dir.join("calculator_history.json")
}

/// (id, what was typed, result), the last one first.
pub fn sums(doc: &Value) -> Vec<(String, String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    doc.as_array().into_iter().flatten().rev().map(|s| (text(&s["Id"]), text(&s["Query"]), text(&s["Result"]))).filter(|s| !s.2.is_empty()).collect()
}

/// Puts a sum last, once.
pub fn add_sum(doc: &mut Value, query: &str, result: &str, now: i64, id: String) {
    let mut all = doc.as_array().cloned().unwrap_or_default();
    all.retain(|s| s["Query"] != query);
    all.push(json!({"Id": id, "Query": query, "Result": result, "Timestamp": format_iso(now)}));
    let extra = all.len().saturating_sub(100);
    *doc = json!(all.split_off(extra));
}

/// Forgets a sum, or all of them.
pub fn forget_sum(doc: &mut Value, id: Option<&str>) {
    if let Some(all) = doc.as_array_mut() {
        all.retain(|s| id.is_some_and(|id| s["Id"] != id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Config;

    #[test]
    fn options_are_read_as_command_palette_writes_them() {
        let dir = std::env::temp_dir().join(format!("toysrust-cmdpal-options-{}", std::process::id()));
        let calc = &EXTENSIONS[0];
        Store::write(&calc.path(&dir), &json!({"calculator.TrigUnit": "1", "calculator.InputUseEnglishFormat": "true", "calculator.CloseOnEnter": "true"})).unwrap();
        let cfg = Config::read(&load(&dir));
        let of = |id| PLUGINS.iter().position(|p| p.id == id).map(|i| (&cfg.plugins[i], &PLUGINS[i])).unwrap();
        let (p, spec) = of(PluginId::Calculator);
        assert_eq!((p.choice(spec, "TrigMode"), p.flag(spec, "InputUseEnglishFormat"), p.flag(spec, "OutputUseEnglishFormat")), (1, true, false));
        // What the file lacks keeps its default.
        let (p, spec) = of(PluginId::Shell);
        assert_eq!(p.choice(spec, "ShellCommandExecution"), 2);
        // Every key exists in Run.
        for e in EXTENSIONS {
            assert!(e.keys.iter().all(|k| e.spec().options.iter().any(|o| o.key == k.0)), "{}", e.file);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sums_are_kept_once_and_the_last_goes_first() {
        let mut doc = Value::Null;
        for (i, q) in ["1+1", "2+2", "1+1"].iter().enumerate() {
            add_sum(&mut doc, q, "x", 0, i.to_string());
        }
        assert_eq!(sums(&doc).iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["2", "1"]);
        forget_sum(&mut doc, Some("2"));
        assert_eq!(sums(&doc).len(), 1);
        for i in 0..150 {
            add_sum(&mut doc, &i.to_string(), "x", 0, i.to_string());
        }
        assert_eq!(sums(&doc).len(), 100);
        forget_sum(&mut doc, None);
        assert!(sums(&doc).is_empty());
    }
}
