//! What is on the shelf, the names of the files we make for text and pictures, and their cleaning up.
use std::{fs, io, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u64,
    pub path: PathBuf,
    /// A file we made, in the shelf's folder: the only kind the shelf ever deletes.
    pub ours: bool,
    /// For a piece of text or a link, what it says.
    pub text: Option<String>,
}

impl Item {
    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
    }
    pub fn link(&self) -> bool {
        self.ours && self.path.extension().is_some_and(|e| e == "url")
    }
}

/// Adds what is not there yet. Returns how many.
pub fn add(all: &mut Vec<Item>, new: Vec<Item>) -> usize {
    let key = |i: &Item| i.path.to_string_lossy().to_lowercase();
    let before = all.len();
    for item in new {
        if !all.iter().any(|i| key(i) == key(&item)) {
            all.push(item);
        }
    }
    all.len() - before
}

/// Takes these off the list and returns them.
pub fn take(all: &mut Vec<Item>, ids: &[u64]) -> Vec<Item> {
    let (out, rest) = std::mem::take(all).into_iter().partition(|i| ids.contains(&i.id));
    *all = rest;
    out
}

/// Deletes a file of ours. Anything that is not a plain file right inside `dir` is left alone.
pub fn delete_ours(dir: &Path, path: &Path) -> bool {
    path.parent() == Some(dir) && path.file_name().is_some() && fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) && fs::remove_file(path).is_ok()
}

/// Deletes what an earlier run left in our folder. A link or junction in its place is not followed.
pub fn sweep(dir: &Path) {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        delete_ours(dir, &entry.path());
    }
}

const NAME_MAX: usize = 60;

/// A file name out of anything, such as a name a web page chose: one component, that Windows accepts.
pub fn sanitize(name: &str, fallback: &str) -> String {
    let last = name.rsplit(['\\', '/']).next().unwrap_or("");
    let clean: String = last.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches([' ', '.']);
    if clean.is_empty() {
        return fallback.into();
    }
    // The extension survives the cut.
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((s, e)) if e.chars().count() <= 10 => (s, Some(e)),
        _ => (clean, None),
    };
    let stem: String = stem.chars().take(NAME_MAX).collect();
    let stem = stem.trim_end_matches([' ', '.']);
    let device = stem.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.ends_with(|c: char| c.is_ascii_digit()));
    let stem = if reserved { format!("_{stem}") } else { stem.to_string() };
    ext.map_or(stem.clone(), |e| format!("{stem}.{e}"))
}

/// The web address a dragged text is, if it is nothing else. Only these kinds: a shortcut to a local file or to
/// some other protocol would run things when opened.
pub fn address(text: &str) -> Option<&str> {
    let t = text.trim();
    let lower = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    (["http://", "https://", "ftp://", "mailto:"].iter().any(|s| lower.starts_with(s)) && !t.chars().any(|c| c.is_whitespace() || c.is_control())).then_some(t)
}

/// The name of the file for a text: its first words.
pub fn text_name(text: &str, fallback: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let words: String = line.chars().take(40).collect();
    format!("{}.txt", sanitize(&words.replace(['\\', '/', '.'], " "), fallback))
}

/// The name of the file for a link: where it goes.
pub fn link_name(url: &str, fallback: &str) -> String {
    let rest = url.split_once(':').map_or(url, |(_, r)| r).trim_start_matches('/');
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    format!("{}.url", sanitize(host.trim_start_matches("www."), fallback))
}

/// A new file in `dir` with this name, or "name (2)" and so on. Never one that exists.
pub fn create(dir: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    fs::create_dir_all(dir)?;
    let (stem, ext) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    for n in 1..1000 {
        let path = dir.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}){ext}") });
        match fs::File::options().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toysrust-shelf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn item(id: u64, path: &str) -> Item {
        Item { id, path: path.into(), ours: false, text: None }
    }

    #[test]
    fn the_list_keeps_one_of_each() {
        let mut all = vec![];
        assert_eq!(add(&mut all, vec![item(1, r"C:\a\x.txt"), item(2, r"C:\a\y"), item(3, r"c:\A\X.TXT")]), 2);
        assert_eq!(add(&mut all, vec![item(4, r"C:\a\y")]), 0);
        assert_eq!(take(&mut all, &[2, 9]).iter().map(|i| i.id).collect::<Vec<_>>(), [2]);
        assert_eq!(all.iter().map(|i| i.name()).collect::<Vec<_>>(), ["x.txt"]);
    }

    #[test]
    fn names_are_safe() {
        assert_eq!(sanitize(r"..\..\Windows\evil?.exe", "f"), "evil.exe");
        assert_eq!([sanitize("..", "f"), sanitize("  . ", "f"), sanitize("a/", "f")], ["f", "f", "f"]);
        assert_eq!([sanitize("con.txt", "f"), sanitize("Lpt1", "f"), sanitize("a:stream", "f")], ["_con.txt", "_Lpt1", "a stream"]);
        let long = sanitize(&format!("{}.jpeg", "é".repeat(300)), "f");
        assert_eq!(long.chars().count(), NAME_MAX + 5);
        assert_eq!(text_name("\n  Hello: world / 1.5\nmore", "Text"), "Hello world 1 5.txt");
        assert_eq!(text_name("  \n ", "Text"), "Text.txt");
        assert_eq!(link_name("https://www.example.com/a/b?c", "Link"), "example.com.url");
        assert_eq!(address(" https://example.com/x "), Some("https://example.com/x"));
        assert_eq!([address("see https://example.com"), address("file:///C:/x.exe"), address("javascript:alert(1)"), address("http://a\r\nIconFile=\\\\evil")], [None; 4]);
    }

    #[test]
    fn only_our_own_folder_is_cleaned() {
        let root = temp("clean");
        let dir = root.join("Items");
        let (first, _) = create(&dir, "a.txt").unwrap();
        let (second, _) = create(&dir, "a.txt").unwrap();
        assert_eq!(second, dir.join("a (2).txt"));
        let outside = root.join("mine.txt");
        fs::write(&outside, "mine").unwrap();
        fs::create_dir(dir.join("folder")).unwrap();
        fs::write(dir.join("folder").join("deep.txt"), "").unwrap();
        for path in [outside.clone(), dir.join("..").join("mine.txt"), dir.clone(), dir.join(".."), dir.join("folder"), dir.join("folder").join("deep.txt")] {
            assert!(!delete_ours(&dir, &path), "{}", path.display());
        }
        assert!(delete_ours(&dir, &first) && !first.exists());
        sweep(&dir);
        assert!(!second.exists() && outside.exists() && dir.join("folder").join("deep.txt").exists());
        // Sweeping a folder that is not there, or a file, does nothing.
        sweep(&outside);
        sweep(&root.join("none"));
        assert!(outside.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
