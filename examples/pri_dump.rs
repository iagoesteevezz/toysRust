//! Development tool: writes the strings of a PRI file as `<outdir>/<code>.json`, one per language of
//! ToysRust, keyed as in `assets/strings` (`Resources/X/Header` becomes `X.Header`).
//!
//! `cargo run --example pri_dump -- <file.pri> <outdir>`
//!
//! A PRI file is a table of contents and sections. The ones read here: `[mrm_hschema]` (the tree of
//! resource names), `[mrm_res_map__]` (which candidates each name has), `[mrm_decn_info]` (the
//! qualifiers, such as the language, of each candidate) and `[mrm_dataitem]` (the texts).
use std::collections::{BTreeMap, BTreeSet};

const LANGUAGES: [(&str, &str); 17] = [("en", "en-US"), ("es", "es-ES"), ("fr", "fr-FR"), ("de", "de-DE"), ("it", "it-IT"), ("pt", "pt-BR"), ("ja", "ja-JP"), ("zh", "zh-CN"), ("ru", "ru-RU"), ("pl", "pl-PL"), ("tr", "tr-TR"), ("ko", "ko-KR"), ("uk", "uk-UA"), ("nl", "nl-NL"), ("tw", "zh-TW"), ("ar", "ar-SA"), ("cs", "cs-CZ")];
const LANGUAGE_QUALIFIER: u16 = 0;

/// Little-endian reader over a part of the file.
#[derive(Clone, Copy)]
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn new(data: &'a [u8]) -> Self {
        Bytes { data, at: 0 }
    }
    fn take(&mut self, n: usize) -> &'a [u8] {
        let out = &self.data[self.at..self.at + n];
        self.at += n;
        out
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    /// The bytes from `offset` on, counted from the start of this part.
    fn from(&self, offset: usize) -> Bytes<'a> {
        Bytes::new(&self.data[offset..])
    }
    /// UTF-16 up to a null or the end.
    fn utf16z(&mut self) -> String {
        let mut units = vec![];
        while self.at + 1 < self.data.len() {
            match self.u16() {
                0 => break,
                u => units.push(u),
            }
        }
        String::from_utf16_lossy(&units)
    }
}

struct Section<'a> {
    kind: &'a [u8],
    body: Bytes<'a>,
}

/// The sections of the file, in the order of the table of contents: other sections name them by index.
fn sections(file: &[u8]) -> Vec<Section<'_>> {
    assert!(file.starts_with(b"mrm_pri"), "not a PRI file");
    let mut header = Bytes { data: file, at: 16 };
    let (toc, start) = (header.u32() as usize, header.u32() as usize);
    let count = header.u16() as usize;
    (0..count)
        .map(|i| {
            // 16 bytes of name, two words of flags, qualifier, offset and length.
            let mut e = Bytes { data: file, at: toc + 32 * i + 24 };
            let (offset, length) = (e.u32() as usize, e.u32() as usize);
            let s = &file[start + offset..start + offset + length];
            // The section repeats its name in a 32-byte header and ends with an 8-byte trailer.
            Section { kind: &s[..16], body: Bytes::new(&s[32..s.len() - 8]) }
        })
        .collect()
}

/// For each item of the schema, its full name.
fn schema_names(body: Bytes) -> Vec<String> {
    let mut b = body;
    b.u16(); // 1
    let unique_length = b.u16() as usize;
    let name_length = b.u16() as usize;
    b.u16();
    let extended = b.data[b.at..].starts_with(b"[def_hnames");
    if extended {
        b.take(16);
    }
    b.take(2 + 2 + 4 + 4); // version, flags, checksum
    b.take(4 + 4); // number of scopes and of items in the version
    b.take(2 * (unique_length + name_length));
    b.u16(); // zero
    b.u16(); // longest path
    b.u16(); // zero
    let entries = b.u32() as usize;
    let scopes = b.u32() as usize;
    let items = b.u32() as usize;
    let unicode_length = b.u32() as usize;
    b.u32();
    if extended {
        b.u32();
    }
    assert_eq!(entries, scopes + items, "unexpected schema header");

    struct Entry {
        parent: usize,
        name_length: usize,
        flags: u8,
        name_offset: usize,
        index: usize,
    }
    let list: Vec<Entry> = (0..entries)
        .map(|_| {
            let parent = b.u16() as usize;
            b.u16(); // length of the full path
            b.u16(); // first letter, in capitals
            let name_length = b.u8() as usize;
            let flags = b.u8();
            let name_offset = b.u16() as usize | ((flags as usize & 0xF) << 16);
            let index = b.u16() as usize;
            Entry { parent, name_length, flags, name_offset, index }
        })
        .collect();
    // Children of each scope and the order of the items: not needed, the entries say both.
    b.take(8 * scopes + 2 * items);
    let unicode = b.at;
    let ascii = unicode + 2 * unicode_length;

    let name = |e: &Entry| -> String {
        if e.flags & 0x20 != 0 {
            b.data[ascii + e.name_offset..][..e.name_length].iter().map(|&c| c as char).collect()
        } else {
            b.from(unicode + 2 * e.name_offset).utf16z()
        }
    };
    let mut names = vec![String::new(); items];
    for e in list.iter().filter(|e| e.flags & 0x10 == 0) {
        let mut path = vec![name(e)];
        let mut at = e.parent;
        // The root is its own parent.
        while at != 0 {
            path.push(name(&list[at]));
            at = list[at].parent;
        }
        path.reverse();
        names[e.index] = path.join("/");
    }
    names
}

/// For each decision, the language of each of its qualifier sets.
fn decisions(body: Bytes) -> Vec<Vec<Option<String>>> {
    let mut b = body;
    let distinct = b.u16() as usize;
    let qualifiers = b.u16() as usize;
    let sets = b.u16() as usize;
    let count = b.u16() as usize;
    let indices = b.u16() as usize;
    b.u16(); // length of the values
    let mut pairs = |n: usize| -> Vec<(usize, usize)> { (0..n).map(|_| (b.u16() as usize, b.u16() as usize)).collect() };
    let decision_list = pairs(count);
    let set_list = pairs(sets);
    let qualifier_list: Vec<usize> = (0..qualifiers)
        .map(|_| {
            let d = b.u16() as usize;
            b.take(6); // priority and score
            d
        })
        .collect();
    let distinct_list: Vec<(u16, usize)> = (0..distinct)
        .map(|_| {
            b.u16();
            let kind = b.u16();
            b.take(4);
            (kind, b.u32() as usize)
        })
        .collect();
    let index: Vec<usize> = (0..indices).map(|_| b.u16() as usize).collect();
    let values = b.from(b.at);
    decision_list
        .into_iter()
        .map(|(first, n)| {
            index[first..first + n]
                .iter()
                .map(|&set| {
                    let (first, n) = set_list[set];
                    index[first..first + n].iter().find_map(|&q| {
                        let (kind, offset) = distinct_list[qualifier_list[q]];
                        (kind == LANGUAGE_QUALIFIER).then(|| values.from(2 * offset).utf16z())
                    })
                })
                .collect()
        })
        .collect()
}

/// The strings and blobs of a data item section.
fn data_item<'a>(body: Bytes<'a>, index: usize) -> &'a [u8] {
    let mut b = body;
    b.u32();
    let strings = b.u16() as usize;
    let blobs = b.u16() as usize;
    b.u32(); // length of the data
    let data = b.at + 4 * strings + 8 * blobs;
    let (offset, length) = if index < strings {
        b.at += 4 * index;
        (b.u16() as usize, b.u16() as usize)
    } else {
        b.at += 4 * strings + 8 * (index - strings);
        (b.u32() as usize, b.u32() as usize)
    };
    &b.data[data + offset..data + offset + length]
}

/// A text by the type of its value: UTF-16 for 0 to 2, bytes for the rest.
fn decode(value_type: u32, bytes: &[u8]) -> String {
    let text = match value_type {
        0..=2 => Bytes::new(bytes).utf16z(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    text.trim_end_matches('\0').to_string()
}

/// Every string of the file: name of the resource, then language to text.
fn strings(file: &[u8]) -> BTreeMap<String, BTreeMap<String, String>> {
    let all = sections(file);
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for map in all.iter().filter(|s| s.kind.starts_with(b"[mrm_res_map")) {
        let mut b = map.body;
        let environment_length = b.u16() as usize;
        b.u16(); // number of environment references
        let schema = b.u16() as usize;
        let schema_reference_length = b.u16() as usize;
        let decision = b.u16() as usize;
        let types = b.u16() as usize;
        let to_group_count = b.u16() as usize;
        let group_count = b.u16() as usize;
        let info_count = b.u32() as usize;
        let candidate_count = b.u32() as usize;
        let data_length = b.u32() as usize;
        let large_length = b.u32() as usize;
        b.take(environment_length + schema_reference_length);
        let value_types: Vec<u32> = (0..types).map(|_| (b.u32(), b.u32()).1).collect();
        let pair = |b: &mut Bytes| (b.u16() as usize, b.u16() as usize);
        // (first item, group), (size, first info), (decision, first candidate)
        let mut to_group: Vec<_> = (0..to_group_count).map(|_| pair(&mut b)).collect();
        let mut groups: Vec<_> = (0..group_count).map(|_| pair(&mut b)).collect();
        let mut infos: Vec<_> = (0..info_count).map(|_| pair(&mut b)).collect();
        if large_length > 0 {
            let mut l = Bytes::new(b.take(large_length));
            let counts = [l.u32(), l.u32(), l.u32()];
            let wide = |l: &mut Bytes, n: u32| -> Vec<(usize, usize)> { (0..n).map(|_| (l.u32() as usize, l.u32() as usize)).collect() };
            to_group.extend(wide(&mut l, counts[0]));
            groups.extend(wide(&mut l, counts[1]));
            infos.extend(wide(&mut l, counts[2]));
        }
        let candidates = b.at;
        // Candidates vary in length: find where each one starts.
        let mut starts = vec![];
        for _ in 0..candidate_count {
            starts.push(b.at);
            match b.u8() {
                0 => b.take(7),
                1 => b.take(7),
                other => panic!("unknown candidate type {other} at {}", b.at - candidates),
            };
        }
        let inline = b.take(data_length);
        let names = schema_names(all[schema].body);
        let languages = decisions(all[decision].body);
        for (first_item, group) in to_group {
            // A group past the end of the table stands for a single item info.
            let (size, first_info) = groups.get(group).copied().unwrap_or_else(|| (1, group - groups.len()));
            for i in 0..size {
                let (decision, first_candidate) = infos[first_info + i];
                let name = &names[first_item + i];
                for (c, language) in languages[decision].iter().enumerate() {
                    let Some(language) = language else { continue };
                    let mut at = Bytes { data: map.body.data, at: starts[first_candidate + c] };
                    let kind = at.u8();
                    let value_type = value_types[at.u8() as usize];
                    let bytes = if kind == 0 {
                        let length = at.u16() as usize;
                        let offset = at.u32() as usize;
                        &inline[offset..offset + length]
                    } else {
                        let source = at.u16();
                        assert_eq!(source, 0, "{name}: text kept in another file");
                        let item = at.u16() as usize;
                        let section = at.u16() as usize;
                        data_item(all[section].body, item)
                    };
                    // Paths point to files of the program, not texts.
                    if matches!(value_type, 1 | 5 | 6) {
                        continue;
                    }
                    out.entry(name.clone()).or_default().insert(language.clone(), decode(value_type, bytes));
                }
            }
        }
    }
    out
}

/// `Resources/X/Header` becomes `X.Header`, also below the name of a PowerToys library. The other
/// trees are the libraries of Windows and third parties (`Microsoft.UI.Xaml/…`): not PowerToys' words.
fn key(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split('/').collect();
    let at = match parts[..] {
        ["Resources", ..] => 1,
        [library, "Resources", ..] if library.starts_with("PowerToys.") => 2,
        _ => return None,
    };
    Some(parts[at..].join("."))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, outdir] = &args[..] else {
        eprintln!("usage: pri_dump <file.pri> <outdir>");
        std::process::exit(2);
    };
    let all = strings(&std::fs::read(file).expect("cannot read the PRI file"));
    let mut tables: [BTreeMap<String, String>; LANGUAGES.len()] = Default::default();
    let (mut other_names, mut languages, mut clashes) = (vec![], BTreeSet::new(), BTreeSet::new());
    for (name, texts) in &all {
        languages.extend(texts.keys().cloned());
        let Some(key) = key(name) else {
            other_names.push(name);
            continue;
        };
        for (table, (_, tag)) in tables.iter_mut().zip(LANGUAGES) {
            if let Some((_, text)) = texts.iter().find(|(language, _)| language.eq_ignore_ascii_case(tag))
                && table.insert(key.clone(), text.clone()).is_some_and(|old| old != *text)
            {
                clashes.insert(key.clone());
            }
        }
    }
    println!("{file}: {} names, {} languages", all.len(), languages.len());
    if !other_names.is_empty() {
        println!("  {} names that are not PowerToys', such as {:?}", other_names.len(), &other_names[..other_names.len().min(3)]);
    }
    if !clashes.is_empty() {
        println!("  keys with two texts: {clashes:?}");
    }
    if tables.iter().all(BTreeMap::is_empty) {
        println!("  no strings");
        return;
    }
    std::fs::create_dir_all(outdir).unwrap();
    for (table, (code, _)) in tables.iter().zip(LANGUAGES) {
        println!("  {code}: {}", table.len());
        std::fs::write(format!("{outdir}/{code}.json"), serde_json::to_string_pretty(table).unwrap() + "\n").unwrap();
    }
}
