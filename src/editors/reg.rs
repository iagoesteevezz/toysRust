//! `.reg` files as Registry Preview reads them: the tree of keys they touch, the values of each and
//! what in them cannot be understood. This follows its parser line by line, oddities included.
use crate::app::tr;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark { Key, Deleted, Error }

#[derive(Debug)]
pub struct Key {
    pub name: String,
    pub path: String,
    pub mark: Mark,
    pub children: Vec<usize>,
    pub values: Vec<Value>,
}

#[derive(Debug, PartialEq)]
pub struct Value {
    pub name: String,
    /// `REG_SZ` and the like, `ERROR`, or nothing for a value being deleted.
    pub kind: &'static str,
    /// As shown, not as written.
    pub data: String,
}

#[derive(Default, Debug)]
pub struct Tree {
    pub keys: Vec<Key>,
    pub roots: Vec<usize>,
    by_path: HashMap<String, usize>,
}

const ROOTS: [(&str, &str); 5] = [("HKEY_CLASSES_ROOT", "HKCR"), ("HKEY_CURRENT_USER", "HKCU"), ("HKEY_LOCAL_MACHINE", "HKLM"), ("HKEY_USERS", "HKU"), ("HKEY_CURRENT_CONFIG", "HKCC")];

/// The path with its root written in full, which the Registry Editor needs.
pub fn full_path(path: &str) -> String {
    let (root, rest) = path.split_at(path.find('\\').unwrap_or(path.len()));
    let long = ROOTS.iter().find(|r| r.1.eq_ignore_ascii_case(root)).map_or(root, |r| r.0);
    format!("{long}{rest}")
}

fn known_root(path: &str) -> bool {
    let root = &path[..path.find('\\').unwrap_or(path.len())];
    ROOTS.iter().any(|r| r.0.eq_ignore_ascii_case(root) || r.1.eq_ignore_ascii_case(root))
}

impl Tree {
    /// Adds a key and the ones above it that are missing.
    fn add(&mut self, path: &str, mut mark: Mark) -> usize {
        let parts: Vec<&str> = path.split('\\').collect();
        let (mut full, mut leaf, mut below) = (path.to_string(), None, None);
        for (i, part) in parts.iter().enumerate().rev() {
            // Only the key itself is struck out, and never a whole branch of the registry.
            if mark == Mark::Deleted && (i + 1 < parts.len() || ROOTS.iter().any(|r| r.0 == *part)) {
                mark = Mark::Key;
            }
            let found = self.by_path.get(&full.to_lowercase()).copied();
            let at = found.unwrap_or_else(|| {
                self.keys.push(Key { name: part.to_string(), path: full.clone(), mark, children: vec![], values: vec![] });
                self.by_path.insert(full.to_lowercase(), self.keys.len() - 1);
                self.keys.len() - 1
            });
            if let Some(child) = below {
                self.keys[at].children.push(child);
            }
            let leaf_at = *leaf.get_or_insert(at);
            if found.is_some() {
                return leaf_at;
            }
            below = Some(at);
            full.truncate(full.len().saturating_sub(part.len() + 1));
            if i == 0 {
                self.roots.push(at);
            }
        }
        leaf.unwrap_or(0)
    }

    /// Whether anything in the file was not understood.
    pub fn has_errors(&self) -> bool {
        self.keys.iter().any(|k| k.mark == Mark::Error || k.values.iter().any(|v| v.kind == "ERROR"))
    }
}

fn strip_ends(s: &str) -> String {
    let mut c = s.chars();
    if s.chars().count() > 1 {
        c.next();
        c.next_back();
    }
    c.as_str().to_string()
}

fn unescape(s: &str) -> String {
    s.replace("\\\\", "\\").replace("\\\"", "\"")
}

fn without_comment(s: &str) -> String {
    s.split(';').next().unwrap_or("").trim_end().to_string()
}

fn key_line(line: &str) -> (String, Mark) {
    let (line, closed) = match line.rfind(']') {
        Some(at) => (line[..=at].to_string(), true),
        None => (format!("{line} "), false),
    };
    let known = closed && line.starts_with('[') && known_root(&line[1..line.len() - 1]);
    (strip_ends(&line), if known { Mark::Key } else { Mark::Error })
}

/// Bytes written as `0a,1b`.
fn bytes(s: &str) -> Option<Vec<u8>> {
    s.split(',').map(|b| (b.len() == 2 && b.bytes().all(|c| c.is_ascii_hexdigit())).then(|| u8::from_str_radix(b, 16).ok()).flatten()).collect()
}

fn dword(s: &str) -> Option<u32> {
    let s = s.trim();
    s.bytes().all(|c| c.is_ascii_hexdigit()).then(|| u32::from_str_radix(s, 16).ok()).flatten()
}

/// What a quoted string holds, if its quotes and backslashes are in order.
fn string(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    if s == "\"" {
        return None;
    }
    let mut i = 1;
    while i < c.len() {
        if c[i - 1] == '\\' {
            if c[i] != '"' && c[i] != '\\' {
                return None;
            }
            i += 1;
        }
        if i < c.len() && c[i - 1] != '\\' && c[i] == '"' {
            return None;
        }
        i += 1;
    }
    Some(unescape(s))
}

fn value_of(kind: &'static str, raw: &str) -> (&'static str, String) {
    let bad = |en, es| ("ERROR", tr(en, es).to_string());
    let bad_string = || bad("(invalid string)", "(cadena no válida)");
    match kind {
        "REG_SZ" => string(raw).map_or_else(bad_string, |s| (kind, s)),
        "REG_BINARY" | "REG_NONE" if raw.is_empty() => (kind, tr("(zero-length binary value)", "(valor binario de longitud cero)").into()),
        "REG_BINARY" | "REG_NONE" => bytes(raw).map_or_else(|| bad("(invalid binary value)", "(valor binario no válido)"), |b| (kind, b.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "))),
        "REG_DWORD" => dword(raw).map_or_else(|| bad("(invalid DWORD value)", "(valor DWORD no válido)"), |n| (kind, format!("0x{n:08x} ({n})"))),
        "REG_QWORD" => bytes(raw).and_then(|b| b.first_chunk().copied()).map_or_else(|| bad("(invalid QWORD value)", "(valor QWORD no válido)"), |b| {
            let n = u64::from_le_bytes(b);
            (kind, format!("0x{n:08x} ({n})"))
        }),
        "REG_EXPAND_SZ" | "REG_MULTI_SZ" => bytes(raw).map_or_else(bad_string, |b| {
            let units: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
            (kind, String::from_utf16_lossy(&units).replace('\0', "\n").trim_end_matches('\n').to_string())
        }),
        _ => (kind, raw.to_string()),
    }
}

const PREFIXES: [(&str, &str); 6] = [("dword:", "REG_DWORD"), ("hex(b):", "REG_QWORD"), ("hex:", "REG_BINARY"), ("hex(2):", "REG_EXPAND_SZ"), ("hex(7):", "REG_MULTI_SZ"), ("hex(0):", "REG_NONE")];

/// None if the text is not a registry file at all.
pub fn parse(text: &str) -> Option<Tree> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text).replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = text.split('\n');
    let header = lines.next().unwrap_or("").to_lowercase();
    if header != "regedit4" && header != "windows registry editor version 5.00" {
        return None;
    }
    let mut tree = Tree::default();
    let mut current = None;
    'file: while let Some(line) = lines.next() {
        let line = if let Some(rest) = line.strip_prefix("@=-") {
            format!("\"(Default)\"=\"\"{rest}")
        } else if let Some(rest) = line.strip_prefix("@=") {
            format!("\"(Default)\"={rest}")
        } else {
            line.to_string()
        };
        if let Some(rest) = line.strip_prefix("[-") {
            let (path, mark) = key_line(&format!("[{rest}"));
            tree.add(&path, if mark == Mark::Error { mark } else { Mark::Deleted });
        } else if line.starts_with('[') {
            let (path, mark) = key_line(&line);
            current = Some(tree.add(&path, mark));
        } else if line.starts_with('"') {
            let value = if let Some(name) = line.strip_suffix("=-") {
                Value { name: strip_ends(name), kind: "", data: String::new() }
            } else {
                let Some((name, raw)) = line.split_once('=') else { break };
                let name = unescape(&strip_ends(name.trim()));
                let mut raw = raw.trim().to_string();
                // What follows the closing quote is a comment.
                if raw.starts_with('"') {
                    raw.truncate(raw.rfind('"').map_or(raw.len(), |i| i + 1));
                }
                let (kind, mut raw) = if raw.starts_with('"') && raw.ends_with('"') {
                    ("REG_SZ", strip_ends(&raw))
                } else if let Some((p, kind)) = PREFIXES.iter().find(|(p, _)| raw.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))) {
                    (*kind, raw.replace(p, ""))
                } else {
                    ("ERROR", raw)
                };
                if kind != "REG_SZ" && kind != "ERROR" {
                    raw = without_comment(if raw == "\\" { ",\\" } else { &raw });
                }
                // Long values go on over the next lines.
                while raw.ends_with(",\\") {
                    raw.truncate(raw.trim_end_matches('\\').len());
                    if raw == "," {
                        raw.clear();
                    }
                    let Some(next) = lines.next() else { break 'file };
                    raw.push_str(without_comment(next).trim_start());
                }
                let (kind, data) = value_of(kind, &raw);
                Value { name, kind, data }
            };
            if let Some(k) = current {
                tree.keys[k].values.push(value);
            }
        }
    }
    if tree.roots.is_empty() {
        return None;
    }
    Some(tree)
}

/// The text of a file whatever it is encoded in.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |b: &[u8], read: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| read(*c)).collect::<Vec<_>>());
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => std::str::from_utf8(bytes).map_or_else(|_| ansi(bytes), str::to_string),
    }
}

/// Files of REGEDIT4 are in the code page of Windows.
fn ansi(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
    let read = |out: Option<&mut [u16]>| unsafe { MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, out) }.max(0) as usize;
    let mut wide = vec![0; read(None)];
    let n = read(Some(&mut wide));
    String::from_utf16_lossy(&wide[..n])
}

/// As the Registry Editor writes them: UTF-16 with its mark and Windows line ends.
pub fn encode(text: &str) -> Vec<u8> {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(body: &str) -> Vec<(String, &'static str, String)> {
        let tree = parse(&format!("Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Test]\r\n{body}\r\n")).unwrap();
        tree.keys[0].values.iter().map(|v| (v.name.clone(), v.kind, v.data.clone())).collect()
    }

    fn one(body: &str) -> (&'static str, String) {
        let v = values(body).remove(0);
        (v.1, v.2)
    }

    #[test]
    fn needs_a_header_and_a_key() {
        for bad in ["", "[HKCU\\A]", "Windows Registry Editor Version 5.00 \r\n[HKCU\\A]", "REGEDIT4\r\n\r\n\"a\"=\"b\""] {
            assert!(parse(bad).is_none(), "{bad:?}");
        }
        assert!(parse("\u{FEFF}regedit4\n[HKCU\\A]").is_some());
    }

    #[test]
    fn keys_make_a_tree() {
        let tree = parse("REGEDIT4\n[HKEY_CURRENT_USER\\A\\B]\n[hkey_current_user\\a\\C] ; x\n[-HKEY_CURRENT_USER\\A\\D]\n[-HKLM]\n[HKEY_WRONG\\x]\n[HKCU\\open").unwrap();
        let show = |i: usize| (tree.keys[i].name.as_str(), tree.keys[i].mark);
        assert_eq!(tree.roots.iter().map(|&i| show(i)).collect::<Vec<_>>(), [("HKEY_CURRENT_USER", Mark::Key), ("HKLM", Mark::Deleted), ("HKEY_WRONG", Mark::Error), ("HKCU", Mark::Error)]);
        let a = &tree.keys[tree.keys[tree.roots[0]].children[0]];
        assert_eq!(a.children.iter().map(|&i| show(i)).collect::<Vec<_>>(), [("B", Mark::Key), ("C", Mark::Key), ("D", Mark::Deleted)]);
        assert!(tree.has_errors());
        assert_eq!((full_path("hkcu\\A"), full_path("HKEY_USERS")), ("HKEY_CURRENT_USER\\A".into(), "HKEY_USERS".into()));
    }

    #[test]
    fn each_type_of_value() {
        assert_eq!(one(r#""s"="a \"q\" \\ b" ; comment"#), ("REG_SZ", r#"a "q" \ b"#.into()));
        assert_eq!(one(r#""s"="""#), ("REG_SZ", String::new()));
        for bad in [r#""s"="a\b""#, r#""s"="a"b""#, r#""s"="open"#, r#""s"=text"#, r#""s"=dword:"#, r#""s"=dword:123456789"#, r#""s"=DWORD:1"#, r#""s"=hex:0,11"#, r#""s"=hex(b):01,02"#, r#""s"=hex(2):zz"#] {
            assert_eq!(one(bad).0, "ERROR", "{bad}");
        }
        assert_eq!(one(r#""d"=dword:0000001f ; thirty one"#), ("REG_DWORD", "0x0000001f (31)".into()));
        assert_eq!(one(r#""q"=hex(b):00,01,00,00,00,00,00,00"#), ("REG_QWORD", "0x00000100 (256)".into()));
        assert_eq!(one(r#""b"=hex:DE,ad"#), ("REG_BINARY", "de ad".into()));
        assert_eq!(one(r#""b"=hex:"#).1, tr("(zero-length binary value)", "(valor binario de longitud cero)"));
        assert_eq!(one(r#""n"=hex(0):01"#), ("REG_NONE", "01".into()));
        assert_eq!(one(r#""e"=hex(2):25,00,41,00,25,00,00,00"#), ("REG_EXPAND_SZ", "%A%".into()));
        assert_eq!(one("\"m\"=hex(7):61,00,00,00,\\\r\n  62,00,00,00,00,00"), ("REG_MULTI_SZ", "a\nb".into()));
        assert_eq!(one("\"b\"=hex:\\\r\n 01,02"), ("REG_BINARY", "01 02".into()));
    }

    #[test]
    fn defaults_and_deletions() {
        let got = values("@=\"d\"\r\n\"gone\"=-\r\n@=-\r\n; comment\r\n  \"indented\"=\"x\"\r\n\"a=b\"");
        assert_eq!(got, [("(Default)".into(), "REG_SZ", "d".into()), ("gone".into(), "", "".into()), ("(Default)".into(), "REG_SZ", "".into()), ("".into(), "ERROR", "b\"".into())]);
        // A value that goes on past the end of the file.
        assert_eq!(parse("REGEDIT4\n[HKCU\\A]\n\"b\"=hex:01,\\").map(|t| t.keys[1].values.len()), Some(0));
    }

    #[test]
    fn files_in_any_encoding_and_saved_as_utf16() {
        let text = "REGEDIT4\r\n[HKCU\\ñ]";
        let saved = encode("REGEDIT4\n[HKCU\\ñ]");
        assert_eq!(&saved[..4], [0xFF, 0xFE, b'R', 0]);
        assert_eq!(decode(&saved), text);
        assert_eq!(decode(text.as_bytes()), text);
        assert_eq!(decode(&[&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat()), text);
        // One byte for each letter, whatever the code page says that 0xF1 is (ñ in the western one).
        let old = decode(b"REGEDIT4\r\n[HKCU\\\xF1]");
        assert!(old.starts_with("REGEDIT4\r\n[HKCU\\") && old.ends_with(']') && !old.contains('\u{FFFD}'), "{old}");
    }
}
