//! What Reopen Window remembers and the rules around it. Nothing here asks Windows anything.
use crate::{logic::is_app_excluded, zones::Rect};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Place {
    /// Where it goes when neither maximized nor minimized, as `GetWindowPlacement` has it.
    pub normal: Rect,
    /// Where it was on screen, which for a snapped window is not the same.
    pub shown: Rect,
    pub maximized: bool,
}

/// A window that was closed. It only lives in memory, and neither its title nor its paths are logged.
#[derive(Clone, Default, PartialEq)]
pub struct Closed {
    pub id: u32,
    pub title: String,
    pub exe: String,
    /// The command line of its process, which may hold secrets: never shown.
    pub line: String,
    /// The identity of a Store or packaged app, or of a site installed as an app.
    pub aumid: String,
    /// The identity its window gives itself, which an entry of the Start menu may have.
    pub menu: String,
    /// A window of ToysRust.
    pub ours: bool,
    /// What an Explorer window showed; empty for a program.
    pub folder: String,
    pub class: String,
    pub admin: bool,
    /// Its process had other windows, so the documents it was started with may be those of another.
    pub shared: bool,
    pub place: Place,
    /// Seconds since 1970.
    pub at: i64,
}

pub const EXPLORER: &str = "CabinetWClass";

pub struct Rules {
    pub keep: usize,
    pub folders: bool,
    pub programs: bool,
    /// Upper case.
    pub excluded: Vec<String>,
}

/// Programs that run something else, which starting them again would not bring back, and parts of Windows.
const NEVER: [&str; 24] = [
    "java", "javaw", "python", "pythonw", "py", "node", "dotnet", "wscript", "cscript", "mshta", "rundll32", "dllhost", "msiexec", "werfault",
    "consent", "logonui", "lockapp", "openwith", "pickerhost", "textinputhost", "shellhost", "startmenuexperiencehost", "searchhost", "applicationframehost",
];
const BROWSERS: [&str; 11] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "iexplore", "chromium", "librewolf", "waterfox", "zen"];
/// A program given one of these as an argument may run it.
const RUNS: [&str; 10] = [".exe", ".com", ".bat", ".cmd", ".ps1", ".vbs", ".msi", ".scr", ".lnk", ".reg"];
/// Consoles take a command or a script, so they start empty, and in the user's folder.
const CONSOLES: [&str; 5] = ["cmd", "powershell", "pwsh", "windowsterminal", "conhost"];

/// Our windows that are remembered: the settings and the editors. The others come and go with a shortcut.
pub const OURS: [&str; 10] = ["--settings", "--zones", "--keyboard-editor", "--color-editor", "--hosts", "--environment", "--registry", "--cmd-not-found", "--workspaces", crate::cmdpal::SETTINGS_FLAG];

/// `notepad` for `C:\Windows\notepad.exe`.
pub fn stem(path: &str) -> String {
    let name = path.rsplit('\\').next().unwrap_or(path).to_lowercase();
    name.strip_suffix(".exe").map(str::to_string).unwrap_or(name)
}

/// Installers, uninstallers, updaters and helpers: starting one again would repeat what it did.
fn refused(exe: &str) -> bool {
    let (name, path) = (stem(exe), exe.to_lowercase());
    NEVER.contains(&name.as_str()) || ["setup", "install", "unins", "update"].iter().any(|w| name.contains(w)) || path.contains("\\temp\\") || path.contains("\\systemapps\\")
}

/// A private window of a browser, as far as its arguments and its title tell.
fn private(c: &Closed) -> bool {
    BROWSERS.contains(&stem(&c.exe).as_str())
        && (c.line.split_whitespace().any(|a| ["--incognito", "--inprivate", "-inprivate", "-private-window", "--private-window", "-private"].contains(&a.to_lowercase().as_str()))
            || ["InPrivate", "Private Browsing", "Navegación privada"].iter().any(|w| c.title.contains(w)))
}

pub fn allowed(c: &Closed, rules: &Rules) -> bool {
    // An Explorer window whose folder could not be read has no way back.
    let kind = if c.folder.is_empty() { rules.programs && c.class != EXPLORER && !refused(&c.exe) && !private(c) } else { rules.folders };
    kind && !c.title.is_empty() && !c.exe.is_empty() && !is_app_excluded(&c.exe.to_uppercase(), &c.title.to_uppercase(), &rules.excluded)
}

/// Newest first. The same folder, or the same window of a program, is there once.
pub fn push(stack: &mut Vec<Closed>, mut c: Closed, rules: &Rules) {
    if !allowed(&c, rules) {
        return;
    }
    // Not every private window can be told, so of a page only the name of the browser is kept.
    if c.aumid.is_empty() && BROWSERS.contains(&stem(&c.exe).as_str()) {
        c.title = [" - ", " \u{2014} ", " \u{2013} "].iter().filter_map(|s| c.title.rfind(s).map(|i| (i, &c.title[i + s.len()..]))).max_by_key(|f| f.0).map_or_else(|| stem(&c.exe), |f| f.1.to_string());
    }
    stack.retain(|e| if c.folder.is_empty() { !(e.folder.is_empty() && e.exe == c.exe && e.aumid == c.aumid && e.line == c.line && e.title == c.title) } else { e.folder != c.folder });
    stack.insert(0, c);
    stack.truncate(rules.keep);
}

/// A whole path: the folder the program started in is not known, so the others mean nothing.
fn whole(a: &str) -> bool {
    a.starts_with(r"\\") || a.as_bytes().get(1..3) == Some(b":\\")
}

/// Of the arguments it had, only the documents and folders that are still there. Options are left out, since
/// one may repeat an action; with them go passwords and tokens.
pub fn arguments(exe: &str, args: &[String], exists: impl Fn(&str) -> bool) -> String {
    let name = stem(exe);
    if BROWSERS.contains(&name.as_str()) || CONSOLES.contains(&name.as_str()) || name == "regedit" {
        return String::new();
    }
    let kept = args.iter().skip(1).filter(|a| whole(a) && !RUNS.iter().any(|e| a.to_lowercase().ends_with(e)) && exists(a));
    kept.map(|a| crate::sys::quoted(a)).collect::<Vec<_>>().join(" ")
}

/// (what to open, its arguments, the folder it starts in)
pub fn command(c: &Closed, args: &[String], home: &str, exists: impl Fn(&str) -> bool) -> (String, String, String) {
    if !c.folder.is_empty() {
        // "This PC" and the like have a name only the shell understands.
        let folder = if c.folder.starts_with("::") { format!("shell:{}", c.folder) } else { c.folder.clone() };
        return (folder, String::new(), String::new());
    }
    if c.ours {
        // Ours are safe to repeat, and say which window it is.
        return (c.exe.clone(), args.iter().skip(1).map(|a| crate::sys::quoted(a)).collect::<Vec<_>>().join(" "), String::new());
    }
    // Steam's windows are of a helper that does nothing by itself.
    let steam = c.exe.match_indices('\\').map(|(i, _)| format!(r"{}\steam.exe", &c.exe[..i])).filter(|p| stem(&c.exe) == "steamwebhelper" && exists(p)).last();
    if let Some(steam) = steam {
        return (steam, String::new(), String::new());
    }
    let named = |a: &str| !c.shared || c.title.to_lowercase().contains(&stem(a.trim_end_matches('\\')).rsplit_once('.').map_or_else(|| stem(a.trim_end_matches('\\')), |n| n.0.to_string()));
    let args = arguments(&c.exe, args, |a| named(a) && exists(a));
    if !c.aumid.is_empty() {
        return (format!(r"shell:AppsFolder\{}", c.aumid), args, String::new());
    }
    let dir = if CONSOLES.contains(&stem(&c.exe).as_str()) { home } else { c.exe.rsplit_once('\\').map_or("", |p| p.0) };
    (c.exe.clone(), args, dir.to_string())
}

/// Some toolkits make up a class name each time they start.
pub fn same_class(a: &str, b: &str) -> bool {
    a == b || ["WindowsForms10.", "HwndWrapper[", "Afx:"].iter().any(|p| a.starts_with(p) && b.starts_with(p))
}

/// `r` if its title bar can still be reached on one of `screens`; else as large, in the middle of the first.
pub fn fit(r: Rect, screens: &[Rect]) -> Rect {
    let reachable = screens.iter().any(|s| r.right.min(s.right) - r.left.max(s.left) >= 100.min(r.width()) && r.top >= s.top - 16 && r.top <= s.bottom - 24);
    let Some(s) = screens.first().filter(|_| !reachable) else { return r };
    let (w, h) = (r.width().min(s.width()), r.height().min(s.height()));
    let (x, y) = (s.left + (s.width() - w) / 2, s.top + (s.height() - h) / 2);
    Rect::new(x, y, x + w, y + h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules { keep: 3, folders: true, programs: true, excluded: vec![] }
    }
    fn app(exe: &str, title: &str) -> Closed {
        Closed { exe: exe.into(), title: title.into(), ..Default::default() }
    }
    fn folder(path: &str) -> Closed {
        Closed { folder: path.into(), ..app(r"C:\Windows\explorer.exe", "Docs") }
    }
    fn titles(s: &[Closed]) -> Vec<&str> {
        s.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn the_newest_is_first_up_to_the_limit_and_once() {
        let (mut s, r) = (vec![], rules());
        for t in ["a", "b", "c", "d", "b"] {
            push(&mut s, app(r"C:\x\editor.exe", t), &r);
        }
        assert_eq!(titles(&s), ["b", "d", "c"]);
        let mut s = vec![];
        push(&mut s, folder(r"C:\a"), &r);
        push(&mut s, Closed { title: "other".into(), ..folder(r"C:\a") }, &r);
        assert_eq!(titles(&s), ["other"], "the same folder is there once");
    }

    #[test]
    fn pages_are_not_shown() {
        let mut s = vec![];
        for (exe, title) in [("chrome", "My bank - Google Chrome"), ("firefox", "A - b \u{2014} Mozilla Firefox"), ("opera", "page")] {
            push(&mut s, app(&format!(r"C:\x\{exe}.exe"), title), &rules());
        }
        assert_eq!(titles(&s), ["opera", "Mozilla Firefox", "Google Chrome"]);
    }

    #[test]
    fn a_document_of_another_window_is_not_opened() {
        let args = ["word.exe", r"C:\d\Letter.v2.docx"].map(String::from);
        let c = |title: &str, shared| command(&Closed { shared, ..app(r"C:\p\word.exe", title) }, &args, "", |_| true).1;
        assert!(c("Other - Word", true).is_empty());
        assert!(!c("letter.v2 - Word", true).is_empty() && !c("Other - Word", false).is_empty());
    }

    #[test]
    fn what_is_left_out() {
        let kept = |c: &Closed, r: &Rules| allowed(c, r);
        let r = rules();
        assert!(kept(&app(r"C:\Windows\notepad.exe", "a"), &r) && kept(&folder(r"C:\a"), &r));
        for exe in [r"C:\d\SetupX.exe", r"C:\p\unins000.exe", r"C:\p\uninstall.exe", r"C:\u\AppData\Local\Temp\x\run.exe", r"C:\p\pythonw.exe", r"C:\Windows\System32\msiexec.exe", r"C:\Windows\SystemApps\x\y.exe", ""] {
            assert!(!kept(&app(exe, "a"), &r), "{exe}");
        }
        assert!(!kept(&app(r"C:\a.exe", ""), &r), "without a title");
        assert!(!kept(&Closed { class: EXPLORER.into(), ..app(r"C:\Windows\explorer.exe", "a") }, &r), "a folder that was not read");
        let chrome = app(r"C:\c\chrome.exe", "Page - Google Chrome");
        assert!(kept(&chrome, &r));
        assert!(!kept(&Closed { line: "chrome.exe --incognito".into(), ..chrome }, &r));
        assert!(!kept(&app(r"C:\e\msedge.exe", "Page - [InPrivate] - Microsoft Edge"), &r));
        assert!(!kept(&folder(r"C:\a"), &Rules { folders: false, ..rules() }));
        assert!(!kept(&app(r"C:\a.exe", "a"), &Rules { programs: false, ..rules() }));
        assert!(!kept(&app(r"C:\x\Notepad.exe", "a"), &Rules { excluded: vec!["NOTEPAD".into()], ..rules() }));
    }

    #[test]
    fn only_documents_that_are_there_are_given_again() {
        let list = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let there = |p: &str| !p.contains("gone");
        let args = list(&["editor.exe", "--install", "/uninstall", "--token=abc", r"C:\a b\x.txt", r"C:\gone.txt", "relative.txt", r"C:\x\other.exe", r"C:\y.ps1", r"\\server\share\d\"]);
        assert_eq!(arguments(r"C:\e\editor.exe", &args, there), r#""C:\a b\x.txt" "\\server\share\d\\""#);
        for exe in [r"C:\c\chrome.exe", r"C:\Windows\System32\cmd.exe", r"C:\p\pwsh.exe", r"C:\Windows\regedit.exe"] {
            assert_eq!(arguments(exe, &args, there), "", "{exe}");
        }
    }

    #[test]
    fn what_is_started() {
        let none: [String; 0] = [];
        let c = |c: Closed| command(&c, &none, r"C:\Users\me", |_| true);
        assert_eq!(c(folder("::{20D04FE0}")).0, "shell:::{20D04FE0}");
        assert_eq!(c(folder(r"D:\x")), (r"D:\x".into(), "".into(), "".into()));
        assert_eq!(c(app(r"C:\p\a.exe", "t")), (r"C:\p\a.exe".into(), "".into(), r"C:\p".into()));
        assert_eq!(c(app(r"C:\Windows\System32\cmd.exe", "t")).2, r"C:\Users\me");
        let steam = command(&app(r"C:\Steam\bin\cef\steamwebhelper.exe", "Steam"), &none, "", |p| p == r"C:\Steam\steam.exe");
        assert_eq!(steam.0, r"C:\Steam\steam.exe");
        let args = ["t.exe", "--settings", "--page", "Color Picker"].map(String::from);
        assert_eq!(command(&Closed { ours: true, ..app(r"C:\t\t.exe", "ToysRust") }, &args, "", |_| true).1, r#""--settings" "--page" "Color Picker""#);
        assert_eq!(c(Closed { aumid: "Pfn!App".into(), ..app(r"C:\w\a.exe", "t") }).0, r"shell:AppsFolder\Pfn!App");
    }

    #[test]
    fn the_new_window_and_the_place_for_it() {
        assert!(same_class("Notepad", "Notepad") && !same_class("Notepad", "Splash"));
        assert!(same_class("HwndWrapper[a;;1]", "HwndWrapper[a;;2]"));
        let screens = [Rect::new(0, 0, 1920, 1040), Rect::new(1920, 0, 3840, 1040)];
        let second = Rect::new(2000, 100, 2800, 700);
        assert_eq!(fit(second, &screens), second);
        assert_eq!(fit(second, &screens[..1]), Rect::new(560, 220, 1360, 820), "its monitor is gone");
        assert_eq!(fit(Rect::new(0, -900, 4000, 900), &screens[..1]), Rect::new(0, 0, 1920, 1040));
        assert_eq!(fit(second, &[]), second);
    }
}
