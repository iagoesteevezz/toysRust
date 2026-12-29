//! What PowerRename does to a name besides the search: letter case, trimming, `$YYYY`-like tokens
//! and the counters and random strings between `${` and `}`.
use super::regex::{is_punct, is_space, lower, upper};
use std::hash::{BuildHasher, RandomState};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetUserDefaultLocaleName, NormalizationC, NormalizeString};
use windows::Win32::System::Com::CoCreateGuid;
use windows::core::{HSTRING, PCWSTR};

pub(super) const MAX_PATH: usize = 260;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
fn starts(text: &[u16], s: &str) -> bool { text.iter().copied().take(s.len()).eq(s.bytes().map(u16::from)) }
const DOLLAR: u16 = b'$' as u16;
const DOT: u16 = b'.' as u16;

/// Where the extension begins (its dot included), as `std::filesystem::path::extension` sees it.
pub fn extension_at(name: &[u16]) -> usize {
    match name.iter().rposition(|&c| c == DOT) { Some(i) if i > 0 && name != [DOT, DOT] => i, _ => name.len() }
}

/// NFC, so names that look the same are the same. Text that is not valid UTF-16 stays as it is.
pub fn nfc(s: &[u16]) -> Vec<u16> {
    if s.is_empty() || s.iter().all(|&c| c < 0x300) { return s.to_vec(); }
    unsafe {
        let mut out = vec![0; NormalizeString(NormalizationC, s, None).max(0) as usize];
        let n = NormalizeString(NormalizationC, s, Some(&mut out));
        if n > 0 { out.truncate(n as usize); out } else { s.to_vec() }
    }
}

/// No-break spaces count as spaces when searching.
pub fn normalize(s: &[u16]) -> Vec<u16> { nfc(&s.iter().map(|&c| if c == 0xA0 { b' ' as u16 } else { c }).collect::<Vec<_>>()) }

pub fn trim(name: &[u16]) -> &[u16] {
    let start = name.iter().position(|&c| !is_space(c)).unwrap_or(name.len());
    let end = name.iter().rposition(|&c| !is_space(c) && c != DOT).map_or(start, |i| i + 1);
    &name[start..end.max(start)]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case { Upper, Lower, Title, Sentence, Capitalized }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scope { #[default] Whole, Name, Extension }

const SMALL_WORDS: [&str; 16] = ["a", "an", "to", "the", "at", "by", "for", "in", "of", "on", "up", "and", "as", "but", "or", "nor"];

pub fn change_case(name: &[u16], case: Case, scope: Scope, is_folder: bool) -> Vec<u16> {
    change_case_in(name, case, scope, is_folder, dotted_i(&user_locale()))
}

fn change_case_in(name: &[u16], case: Case, scope: Scope, is_folder: bool, dotted_i: bool) -> Vec<u16> {
    let (stem, extension) = name.split_at(if is_folder { name.len() } else { extension_at(name) });
    let map = |s: &[u16], f: fn(u16) -> u16| s.iter().map(|&c| f(c)).collect::<Vec<_>>();
    if let Case::Upper | Case::Lower = case {
        let f = if case == Case::Upper { upper } else { lower };
        return match scope {
            Scope::Name if !is_folder => [map(stem, f), extension.to_vec()].concat(),
            Scope::Extension if !is_folder && !extension.is_empty() => [stem.to_vec(), map(extension, f)].concat(),
            _ => map(name, f),
        };
    }
    if scope == Scope::Extension { return name.to_vec(); }
    let mut stem = stem.to_vec();
    if case == Case::Sentence { stem = sentence_case(&nfc(&stem), dotted_i); } else { capitalize(&mut stem, case == Case::Title); }
    stem.extend_from_slice(extension);
    stem
}

fn capitalize(stem: &mut [u16], small_words: bool) {
    let separator = |c: u16| is_space(c) || is_punct(c);
    let end = stem.iter().rposition(|&c| !separator(c)).map_or(0, |i| i + 1);
    let mut first = true;
    for i in 0..end {
        // The letters after an apostrophe go on with the word (don't), unless it opens a quote ('hello')
        let apostrophe = |stem: &[u16]| stem[i - 1] == b'\'' as u16 && i > 1 && !separator(stem[i - 2]);
        if i > 0 && (!separator(stem[i - 1]) || apostrophe(stem)) { stem[i] = lower(stem[i]); continue; }
        if separator(stem[i]) { continue; }
        let len = stem[i..end].iter().position(|&c| separator(c)).unwrap_or(end - i);
        let word = String::from_utf16_lossy(&stem[i..i + len]).to_lowercase();
        let small = small_words && !first && i + len != end && SMALL_WORDS.contains(&&*word);
        stem[i] = if small { lower(stem[i]) } else { first = false; upper(stem[i]) };
    }
}

fn user_locale() -> Vec<u16> {
    let mut name = [0; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut name) };
    name[..(n - 1).max(0) as usize].to_vec()
}
/// Turkish and Azerbaijani, where the capital of i is İ and I is the capital of ı.
fn dotted_i(locale: &[u16]) -> bool { starts(locale, "tr") || starts(locale, "az") }

/// First letter in capitals and the rest not, with full Unicode mappings (ß becomes Ss).
fn sentence_case(stem: &[u16], dotted_i: bool) -> Vec<u16> {
    // Lone surrogates are allowed in file names; they pass through as private characters
    const ESCAPE: u32 = 0x10_0000;
    let text: String = char::decode_utf16(stem.iter().copied()).map(|c| c.unwrap_or_else(|e| char::from_u32(ESCAPE + e.unpaired_surrogate() as u32).expect("in plane 16"))).collect();
    let to_lower = |s: &str| if dotted_i { s.replace('I', "ı").replace('İ', "i").to_lowercase() } else { s.to_lowercase() };
    let at = text.find(|c: char| c.is_alphabetic()).unwrap_or(text.len());
    let mut out = to_lower(&text[..at]);
    let rest = &text[at..];
    if let Some(head) = rest.chars().next() {
        match head {
            'i' if dotted_i => out.push('İ'),
            'Ǆ' | 'ǅ' | 'ǆ' => out.push('ǅ'),
            'Ǉ' | 'ǈ' | 'ǉ' => out.push('ǈ'),
            'Ǌ' | 'ǋ' | 'ǌ' => out.push('ǋ'),
            'Ǳ' | 'ǲ' | 'ǳ' => out.push('ǲ'),
            _ => { let mut up = head.to_uppercase(); out.extend(up.next()); out.extend(up.flat_map(char::to_lowercase)); }
        }
        // Lowercase it all, so that a final sigma knows the letters before it
        out.push_str(&to_lower(rest)[to_lower(head.encode_utf8(&mut [0; 4])).len()..]);
    }
    out.chars().flat_map(|c| match c as u32 { v if (ESCAPE + 0xD800..ESCAPE + 0xE000).contains(&v) => vec![(v - ESCAPE) as u16], _ => c.encode_utf16(&mut [0; 2]).to_vec() }).collect()
}

/// Replaces the tokens after an unescaped `$` (`$$` is a literal one). `token` sees the text after
/// the dollar and answers the length to take and what to write instead of dollar and token.
/// Same as the original's regex_replace of `(([^\$]|^)(\$\$)*)\$token` with `$01value`, which also
/// skips a token right after another one it has just replaced.
fn replace_tokens(text: &[u16], token: impl Fn(&[u16]) -> Option<(usize, Vec<u16>)>) -> Vec<u16> {
    let (mut out, mut i, mut last_end) = (Vec::with_capacity(text.len()), 0, 0);
    while i < text.len() {
        if text[i] != DOLLAR { out.push(text[i]); i += 1; continue; }
        let run = text[i..].iter().take_while(|&&c| c == DOLLAR).count();
        let found = if run % 2 == 1 && (i == 0 || i > last_end) { token(&text[i + run..]) } else { None };
        out.extend(std::iter::repeat_n(DOLLAR, if found.is_some() { run - 1 } else { run }));
        i += run;
        if let Some((len, value)) = found { out.extend(value); i += len; last_end = i; }
    }
    out
}

/// Before a regular expression replaces: `$0` is literal and groups have one digit.
pub fn escape_groups(term: &[u16]) -> Vec<u16> {
    let digit = |text: &[u16], range: std::ops::RangeInclusive<u8>| text.first().copied().filter(|&c| c < 128 && range.contains(&(c as u8)));
    let term = replace_tokens(term, |t| digit(t, b'0'..=b'0').map(|c| (1, vec![DOLLAR, DOLLAR, c])));
    replace_tokens(&term, |t| digit(t, b'1'..=b'9').map(|c| (1, vec![DOLLAR, b'0' as u16, c])))
}

/// `$PARENT_FOLDER_NAME`, as in New+. In a regular expression (`escape`) a dollar of the folder is not one of a group.
pub fn expand_parent(text: &[u16], parent: &[u16], escape: bool) -> Vec<u16> {
    const TOKEN: &str = "PARENT_FOLDER_NAME";
    let value = || parent.iter().flat_map(|&c| std::iter::repeat_n(c, if escape && c == DOLLAR { 2 } else { 1 })).collect();
    replace_tokens(text, |text| starts(text, TOKEN).then(|| (TOKEN.len(), value())))
}

pub fn uses_time(template: &[u16]) -> bool {
    template.split(|&c| c != DOLLAR).filter(|run| run.len() % 2 == 1).any(|run| {
        let end = unsafe { run.as_ptr().offset_from(template.as_ptr()) } as usize + run.len();
        template.get(end).is_some_and(|&c| wide("YMDhmsfHTt").contains(&c))
    })
}

/// `$YYYY`, `$MMM`, `$hh`... `None` if the result does not fit a path.
pub fn expand_time(template: &[u16], time: &SYSTEMTIME, locale: Option<&str>) -> Option<Vec<u16>> {
    let t = time;
    let locale = HSTRING::from_wide(&locale.map_or_else(user_locale, wide));
    let local = |format: &str| {
        let mut out = [0; 128];
        let n = unsafe { GetDateFormatEx(&locale, ENUM_DATE_FORMATS_FLAGS(0), Some(t), &HSTRING::from(format), Some(&mut out), PCWSTR::null()) };
        out[0] = upper(out[0]);
        String::from_utf16_lossy(&out[..(n - 1).max(0) as usize])
    };
    let (hour12, ms) = ((t.wHour + 11) % 12 + 1, t.wMilliseconds);
    let half = if t.wHour < 12 { ("AM", "am") } else { ("PM", "pm") };
    // Longer tokens before their prefixes
    let tokens = [
        ("YYYY", format!("{:04}", t.wYear)), ("YY", format!("{:02}", t.wYear % 100)), ("Y", (t.wYear % 10).to_string()),
        ("MMMM", local("MMMM")), ("MMM", local("MMM")), ("MM", format!("{:02}", t.wMonth)), ("M", t.wMonth.to_string()),
        ("DDDD", local("dddd")), ("DDD", local("ddd")), ("DD", format!("{:02}", t.wDay)), ("D", t.wDay.to_string()),
        ("HH", format!("{hour12:02}")), ("H", hour12.to_string()), ("TT", half.0.into()), ("tt", half.1.into()),
        ("hh", format!("{:02}", t.wHour)), ("h", t.wHour.to_string()), ("mm", format!("{:02}", t.wMinute)), ("m", t.wMinute.to_string()),
        ("ss", format!("{:02}", t.wSecond)), ("s", t.wSecond.to_string()), ("fff", format!("{ms:03}")), ("ff", format!("{:02}", ms / 10)), ("f", (ms / 100).to_string()),
    ];
    // These are metadata tokens
    let metadata = |text: &[u16]| ["DATE_TAKEN_", "DESCRIPTION", "DOCUMENT_ID", "HEIGHT"].iter().any(|m| starts(text, m));
    let mut out = template.to_vec();
    for (token, value) in tokens {
        if out.contains(&DOLLAR) { out = replace_tokens(&out, |text| (starts(text, token) && !(token.len() == 1 && metadata(text))).then(|| (token.len(), wide(&value)))); }
    }
    (out.len() < MAX_PATH).then_some(out)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(Vec<u16>),
    Counter { start: i32, increment: i32, padding: u32 },
    Random { alphabet: String, len: usize },
    Uuid,
}

/// The digits after the first `key` that has them; a number that does not fit is 0, as in the original.
fn option<T: std::str::FromStr + Default>(text: &str, key: &str, signed: bool) -> Option<T> {
    text.match_indices(key).find_map(|(i, _)| {
        let rest = &text[i + key.len()..];
        let digits = rest.strip_prefix('-').filter(|_| signed).unwrap_or(rest);
        let n = digits.bytes().take_while(u8::is_ascii_digit).count();
        (n > 0).then(|| rest[..rest.len() - digits.len() + n].parse().unwrap_or_default())
    })
}

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";

fn random_part(inside: &str) -> Option<Part> {
    if inside.contains("ruuidv4") { return Some(Part::Uuid); }
    let kinds = [("rstringalnum=", false, vec![LETTERS, DIGITS]), ("rstringalpha=", true, vec![LETTERS]), ("rstringdigit=", false, vec![DIGITS])];
    let (mut alphabet, mut len) = (String::new(), None);
    for (key, signed, chars) in kinds {
        if let Some(n) = option::<i64>(inside, key, signed) { len = Some(n.clamp(0, 1000) as usize); alphabet.extend(chars); }
    }
    Some(Part::Random { alphabet, len: len? })
}

/// Splits a replacement around its `${...}`. Those that no active option understands are text.
pub fn parse_parts(term: &[u16], counters: bool, random: bool) -> Vec<Part> {
    let (mut parts, mut text, mut i) = (vec![], vec![], 0);
    while i < term.len() {
        let part = if starts(&term[i..], "${") && let Some(len) = term[i..].iter().position(|&c| c == b'}' as u16) {
            let inside = String::from_utf16_lossy(&term[i..i + len]);
            random.then(|| random_part(&inside)).flatten()
                .or_else(|| counters.then(|| Part::Counter {
                    start: option(&inside, "start=", true).unwrap_or(0),
                    increment: option(&inside, "increment=", true).unwrap_or(1),
                    padding: option(&inside, "padding=", false).unwrap_or(0u32) % MAX_PATH as u32,
                }))
                .map(|p| (p, len + 1))
        } else { None };
        match part {
            Some((part, len)) => { if !text.is_empty() { parts.push(Part::Text(std::mem::take(&mut text))); } parts.push(part); i += len; }
            None => { text.push(term[i]); i += 1; }
        }
    }
    if !text.is_empty() { parts.push(Part::Text(text)); }
    parts
}

impl Part {
    /// The text for the item number `index`; `Text` parts are for the caller to expand.
    pub fn print(&self, index: u32) -> Vec<u16> {
        wide(&match self {
            Part::Text(t) => return t.clone(),
            &Part::Counter { start, increment, padding } => {
                let n = start.wrapping_add((index as i32).wrapping_mul(increment));
                let s = format!("{n:0width$}", width = padding as usize);
                if s.len() + 1 < MAX_PATH { s } else { n.to_string() }
            }
            Part::Random { alphabet, len } => { let random = RandomState::new(); (0..*len).map(|i| alphabet.as_bytes()[(random.hash_one(i) % alphabet.len() as u64) as usize] as char).collect() }
            Part::Uuid => unsafe { CoCreateGuid() }.map(|g| format!("{g:?}")).unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::regex::{Dialect, Regex};
    use super::*;

    fn s(v: &[u16]) -> String { String::from_utf16(v).unwrap() }

    // Ports the cases of HelpersTests.cpp (GetDatedFileNameTests)
    #[test]
    fn time_tokens() {
        let time = SYSTEMTIME { wYear: 2024, wMonth: 3, wDay: 15, wDayOfWeek: 5, wHour: 14, wMinute: 30, wSecond: 45, wMilliseconds: 123 };
        for (template, expected) in [
            ("file_$YYY", "file_24Y"), ("file_$DDD", "file_Fri"), ("file_$MMM", "file_Mar"), ("file_$HHH", "file_02H"), ("file_$Y-$Y-$Y", "file_4-4-4"),
            ("file_$D.$D.$D", "file_15.15.15"), ("file_$YYYY$Y", "file_20244"), ("file_$DDD$D", "file_Fri15"), ("file_$DDDD$DD", "file_Friday15"),
            ("file_$MMM$M", "file_Mar3"), ("$YYYY$M$D", "2024315"), ("file_$Y", "file_4"), ("file-$Y.$Y-$M", "file-4.4-3"), ("file_$YYYY", "file_2024"),
            ("file_$DDDD", "file_Friday"), ("file_$HH", "file_02"), ("file_$fff", "file_123"), ("Photo_$YYYY-$MM-$DD_$hh-$mm-$ss_$fff", "Photo_2024-03-15_14-30-45_123"),
            ("$YYYY_$Y-$Y_$MM_$M", "2024_4-4_03_3"), ("$D-$DD-$DDD-$DDDD", "15-15-Fri-Friday"), ("file_$DDT", "file_15T"), ("file_$YYYYA_$MMB_$DDC", "file_2024A_03B_15C"),
            ("file_$DATE_TAKEN_YYYY", "file_$DATE_TAKEN_YYYY"), ("file_$HEIGHT", "file_$HEIGHT"), ("file_$DEER", "file_15EER"),
            // Right after another equal token the original leaves it
            ("$Y$Y", "4$Y"),
        ] { assert_eq!(s(&expand_time(&wide(template), &time, Some("en-US")).unwrap()), expected, "{template}"); }
        let time = SYSTEMTIME { wYear: 2026, wMonth: 7, wDay: 2, wHour: 11, wMinute: 54, wSecond: 54, wMilliseconds: 123, ..Default::default() };
        let template = wide("$YYYY_$$YYYY_$DATE_TAKEN_YYYY_$HEIGHT_$DD_$hh-$mm-$ss-$fff");
        assert_eq!(s(&expand_time(&template, &time, None).unwrap()), "2026_$$YYYY_$DATE_TAKEN_YYYY_$HEIGHT_02_11-54-54-123");
        assert_eq!(s(&expand_time(&wide("$MMMM"), &SYSTEMTIME { wDay: 1, wMonth: 1, wYear: 2020, ..Default::default() }, Some("es-ES")).unwrap()), "Enero");
        assert_eq!(expand_time(&wide(&"$DDDD_".repeat(50)), &time, None), None);
    }

    #[test]
    fn tokens_are_found_like_the_original_expressions() {
        let mut seed = 7u32;
        let mut roll = |n: u32| { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); (seed >> 16) % n };
        let two = Regex::new(&wide("(([^\\$]|^)(\\$\\$)*)\\$YY"), Dialect::Std, false).unwrap();
        let any = Regex::new(&wide("(([^\\$]|^)(\\$\\$)*)\\$[YM]"), Dialect::Std, false).unwrap();
        let zero = Regex::new(&wide("(([^\\$]|^)(\\$\\$)*)\\$[0]"), Dialect::Std, false).unwrap();
        let other = Regex::new(&wide("(([^\\$]|^)(\\$\\$)*)\\$([1-9])"), Dialect::Std, false).unwrap();
        for _ in 0..3000 {
            let text: Vec<u16> = (0..roll(12)).map(|_| wide("$$$Y1M0a")[roll(8) as usize]).collect();
            let ours = replace_tokens(&text, |t| starts(t, "YY").then(|| (2, wide("24"))));
            assert_eq!(s(&ours), s(&two.replace(&text, &wide("$0124"), false).unwrap()), "{}", s(&text));
            assert_eq!(uses_time(&text), any.is_match(&text).unwrap(), "{}", s(&text));
            let escaped = other.replace(&zero.replace(&text, &wide("$1$$$0"), false).unwrap(), &wide("$1$0$4"), false).unwrap();
            assert_eq!(s(&escape_groups(&text)), s(&escaped), "{}", s(&text));
        }
    }

    #[test]
    fn parts_and_counters() {
        let counter = |t: &str| { let p = parse_parts(&wide(t), true, true); assert_eq!(p.len(), 1, "{t}"); (0..5).map(|i| s(&p[0].print(i))).collect::<Vec<_>>() };
        assert_eq!(counter("${start=10,increment=2,padding=4}"), ["0010", "0012", "0014", "0016", "0018"]);
        assert_eq!(counter("${start=1,increment=-3,padding=3}"), ["001", "-02", "-05", "-08", "-11"]);
        assert_eq!(counter("${anything}"), ["0", "1", "2", "3", "4"]);
        assert_eq!(counter("${start=99999999999}")[0], "0");
        assert_eq!(counter("${padding=259}")[1], "1");
        assert_eq!(counter("${padding=258}")[1].len(), 258);
        assert_eq!(parse_parts(&wide("a${}b"), false, true), [Part::Text(wide("a${}b"))]);
        assert_eq!(parse_parts(&wide("${"), true, true), [Part::Text(wide("${"))]);
        assert_eq!(parse_parts(&wide("a${rstringdigit=2,ruuidv4}"), true, true)[1], Part::Uuid);
        assert_eq!(parse_parts(&wide("${rstringalpha=-4}"), true, true), [Part::Random { alphabet: LETTERS.into(), len: 0 }]);
    }

    // PowerRenameMetadataAndCaseTests.cpp, PowerRenameManagerTests.cpp and PowerRenamePlanningTests.cpp
    #[test]
    fn letter_case() {
        use {Case::*, Scope::*};
        for (name, case, scope, folder, expected) in [
            ("wAR aND pEACE.TxT", Capitalized, Whole, false, "War And Peace.TxT"), ("wAR aND pEACE.TxT", Title, Whole, false, "War and Peace.TxT"),
            ("wAR aND pEACE.TxT", Capitalized, Name, false, "War And Peace.TxT"), ("wAR aND pEACE.TxT", Capitalized, Extension, false, "wAR aND pEACE.TxT"),
            ("wAR aND pEACE.TxT", Title, Extension, false, "wAR aND pEACE.TxT"), ("wAR aND pEACE", Capitalized, Whole, false, "War And Peace"),
            ("wAR aND pEACE.TxT", Capitalized, Whole, true, "War And Peace.Txt"), ("don't STOP", Capitalized, Whole, false, "Don't Stop"),
            ("'hELLO' wORLD", Capitalized, Whole, false, "'Hello' World"),
            ("bar And The To", Title, Whole, true, "Bar and the To"),
            ("the bar i'll and i've you're dogs' the i'd it's i'm don't to y'all", Title, Whole, true, "The Bar I'll and I've You're Dogs' the I'd It's I'm Don't to Y'all"),
            ("'the 'bar' 'i'll' and i've you're dogs' the 'i'd' it's i'm don't to y'all.txt", Title, Whole, false, "'The 'Bar' 'I'll' and I've You're Dogs' the 'I'd' It's I'm Don't to Y'all.txt"),
            ("'bar i'll 'and' i've you're dogs' the i'd it's i'm don't to y'all.txt", Capitalized, Whole, false, "'Bar I'll 'And' I've You're Dogs' The I'd It's I'm Don't To Y'all.txt"),
            ("ñu.tar.Gz", Upper, Name, false, "ÑU.TAR.Gz"), ("ñu.Gz", Upper, Extension, false, "ñu.GZ"), ("abc", Upper, Extension, false, "ABC"), ("a.b", Upper, Name, true, "A.B"),
            ("just a test.txt", Sentence, Whole, false, "Just a test.txt"), ("JUST A TEST.TXT", Sentence, Whole, false, "Just a test.TXT"),
            ("01 - just a test.txt", Sentence, Whole, false, "01 - Just a test.txt"), ("--hello world--.txt", Sentence, Whole, false, "--Hello world--.txt"),
            ("just a test folder", Sentence, Whole, true, "Just a test folder"), ("a.txt", Sentence, Whole, false, "A.txt"), ("123_456.txt", Sentence, Whole, false, "123_456.txt"),
            ("", Sentence, Whole, false, ""), ("just a test.txt", Sentence, Extension, false, "just a test.txt"),
            ("ΦΩΣ.txt", Sentence, Whole, false, "Φως.txt"), ("ΦΩΣ\u{301} TEST.TXT", Sentence, Whole, false, "Φως\u{301} test.TXT"),
            ("\u{10428} TEST.txt", Sentence, Whole, false, "\u{10400} test.txt"), ("01 - \u{10428} \u{10400} TEST.TXT", Sentence, Whole, false, "01 - \u{10400} \u{10428} test.TXT"),
            ("\u{10428} TEST.folder", Sentence, Whole, true, "\u{10400} test.folder"), ("ß TEST.txt", Sentence, Whole, false, "Ss test.txt"),
            ("I\u{301} TEST.txt", Sentence, Whole, false, "Í test.txt"), ("中 TEST.txt", Sentence, Whole, false, "中 test.txt"), ("ǆ A", Sentence, Whole, false, "ǅ a"),
        ] {
            let once = change_case_in(&wide(name), case, scope, folder, false);
            assert_eq!(s(&once), expected);
            assert_eq!(change_case_in(&once, case, scope, folder, false), once, "stable: {name}");
        }
        for (name, expected) in [("I\u{307}stanbul.txt", "İstanbul.txt"), ("01 - İSTANBUL.TXT", "01 - İstanbul.TXT"), ("izmir ILI.txt", "İzmir ılı.txt")] {
            assert_eq!(s(&change_case_in(&wide(name), Sentence, Whole, false, true)), expected);
        }
        for lone in [0xD800, 0xDFFF] {
            let name = [vec![lone], wide(" TEST.txt")].concat();
            assert_eq!(change_case_in(&name, Sentence, Whole, false, false), [vec![lone], wide(" Test.txt")].concat());
        }
    }

    #[test]
    fn trims_and_splits() {
        assert_eq!(s(trim(&wide("\t  report.txt...  "))), "report.txt");
        assert_eq!(s(trim(&wide(" .report.txt "))), ".report.txt");
        assert_eq!(s(trim(&wide(" . . "))), "");
        for (name, at) in [("a.b.txt", 3), (".txt", 4), ("a.", 1), ("..", 2), ("a", 1), ("", 0)] { assert_eq!(extension_at(&wide(name)), at, "{name}"); }
    }
}
