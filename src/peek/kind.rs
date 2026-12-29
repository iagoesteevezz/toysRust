//! What kind of preview a file gets, and the small calculations of the window.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Image, Svg, Markdown, Pdf, Audio, Video, Archive, Text, Other }

const IMAGE: &str = "png jpg jpeg jpe jfif gif bmp dib ico cur tif tiff webp heic heif avif jxr wdp hdp dds qoi psd psb raw dng cr2 cr3 nef arw orf rw2 raf srw pef";
const VIDEO: &str = "mp4 3g2 3gp 3gp2 3gpp asf avi m2t m2ts m4v mkv mov mp4v mts wm wmv webm";
const AUDIO: &str = "aac ac3 amr flac m4a mp3 ogg wav wma";
const ARCHIVE: &str = "zip rar 7z tar nupkg jar gz tgz";

/// Lower case, without the dot.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// `Other` still becomes `Text` if its contents turn out to be text.
pub fn of(name: &str) -> Kind {
    let ext = extension(name);
    let is = |list: &str| list.split(' ').any(|e| e == ext);
    match ext.as_str() {
        "svg" => Kind::Svg,
        "md" | "markdown" | "mdown" | "mkd" | "mkdn" | "mdwn" | "mdtxt" | "mdtext" => Kind::Markdown,
        "pdf" => Kind::Pdf,
        _ if is(IMAGE) => Kind::Image,
        _ if is(VIDEO) => Kind::Video,
        _ if is(AUDIO) => Kind::Audio,
        _ if is(ARCHIVE) => Kind::Archive,
        _ if crate::peek::highlight::language(name).is_some() || matches!(ext.as_str(), "txt" | "log" | "csv" | "tsv") => Kind::Text,
        _ => Kind::Other,
    }
}

/// The text of a file, or None if it is not text. UTF-8 and UTF-16 by their marks; other bytes
/// that are not valid UTF-8 are read as Latin-1.
pub fn decode_text(bytes: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], big: bool| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|&b| if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => Some(utf16(rest, false)),
        [0xFE, 0xFF, rest @ ..] => Some(utf16(rest, true)),
        _ => {
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            if bytes.iter().take(8192).any(|&b| b == 0) {
                return None;
            }
            Some(match std::str::from_utf8(bytes) {
                Ok(s) => s.to_string(),
                Err(_) => bytes.iter().map(|&b| b as char).collect(),
            })
        }
    }
}

/// As Explorer and PowerToys write sizes: three significant figures.
pub fn size_text(bytes: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut v, mut u) = (bytes as f64, 0);
    while v >= 1000. && u + 1 < units.len() {
        v /= 1024.;
        u += 1;
    }
    let decimals = if u == 0 || v >= 100. { 0 } else if v >= 10. { 1 } else { 2 };
    format!("{v:.decimals$} {}", units[u])
}

/// Width and height of an SVG drawing: its own size, else that of its view box.
pub fn svg_size(text: &str) -> Option<(f32, f32)> {
    let start = text.find("<svg")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let attribute = |name: &str| {
        let at = tag.match_indices(name).find(|(i, _)| tag[..*i].ends_with(char::is_whitespace) && tag[i + name.len()..].trim_start().starts_with('='))?.0;
        let rest = tag[at + name.len()..].trim_start()[1..].trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        rest[1..].split(quote).next()
    };
    let length = |v: &str| {
        let v = v.trim();
        let (n, factor) = [("px", 1.), ("pt", 4. / 3.), ("pc", 16.), ("mm", 96. / 25.4), ("cm", 96. / 2.54), ("in", 96.)].iter().find_map(|(u, f)| v.strip_suffix(u).map(|n| (n, *f))).unwrap_or((v, 1.));
        n.trim().parse::<f32>().ok().map(|n| n * factor).filter(|n| *n > 0.)
    };
    if let (Some(w), Some(h)) = (attribute("width").and_then(length), attribute("height").and_then(length)) {
        return Some((w, h));
    }
    let v: Vec<f32> = attribute("viewBox")?.split([' ', ',']).filter_map(|s| s.parse().ok()).collect();
    (v.len() == 4 && v[2] > 0. && v[3] > 0.).then(|| (v[2], v[3]))
}

/// Shrinks `size` to fit in `room`, keeping its proportions; it never grows.
pub fn fit((w, h): (f32, f32), room: (f32, f32)) -> (f32, f32) {
    let k = (room.0 / w.max(1.)).min(room.1 / h.max(1.)).min(1.);
    (w * k, h * k)
}

/// Zoom that keeps the point under the pointer still. `pan` is the offset of the image's centre
/// from the centre of the view and `at` the pointer, also from the centre of the view.
pub fn zoom_at(pan: (f32, f32), at: (f32, f32), factor: f32) -> (f32, f32) {
    (at.0 - (at.0 - pan.0) * factor, at.1 - (at.1 - pan.1) * factor)
}

/// Keeps a picture of `shown` size from being dragged off a view of size `room`.
pub fn clamp_pan(pan: (f32, f32), shown: (f32, f32), room: (f32, f32)) -> (f32, f32) {
    let clamp = |p: f32, s: f32, r: f32| {
        let most = ((s - r) / 2.).max(0.);
        p.clamp(-most, most)
    };
    (clamp(pan.0, shown.0, room.0), clamp(pan.1, shown.1, room.1))
}

/// The item `steps` further on, going round, skipping the deleted ones.
pub fn step(at: usize, steps: isize, gone: &[bool]) -> Option<usize> {
    let left: Vec<usize> = (0..gone.len()).filter(|i| !gone[*i]).collect();
    if left.is_empty() {
        return None;
    }
    // From a deleted item, one step forwards is the first one after it.
    let next = left.partition_point(|&i| i < at);
    let here = left.get(next) == Some(&at);
    let from = next as isize - (!here && steps > 0) as isize;
    Some(left[(from + steps).rem_euclid(left.len() as isize) as usize])
}

/// Columns a character takes in a monospaced font.
fn columns(c: char) -> usize {
    if ('\u{1100}'..='\u{115F}').contains(&c) || ('\u{2E80}'..='\u{9FFF}').contains(&c) || ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{FF00}'..='\u{FF60}').contains(&c) || c >= '\u{1F300}' { 2 } else { 1 }
}

/// The pieces of `lines` shown on each row, as (line, start, end) in bytes, breaking them at `width`
/// columns, after a space if there is one.
pub fn rows(lines: &[String], width: usize) -> Vec<(usize, usize, usize)> {
    let width = width.max(2);
    let mut out = vec![];
    for (n, line) in lines.iter().enumerate() {
        let (mut start, mut used, mut space) = (0, 0, None);
        for (i, c) in line.char_indices() {
            if used + columns(c) > width {
                let cut = space.filter(|&s| s > start).unwrap_or(i);
                out.push((n, start, cut));
                (start, space) = (cut, None);
                used = line[cut..i].chars().map(columns).sum();
            }
            used += columns(c);
            if c == ' ' {
                space = Some(i + 1);
            }
        }
        out.push((n, start, line.len()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_name() {
        for (name, kind) in [("a.PNG", Kind::Image), ("a.svg", Kind::Svg), ("README.md", Kind::Markdown), ("a.pdf", Kind::Pdf), ("a.mkv", Kind::Video), ("a.flac", Kind::Audio), ("a.tar.gz", Kind::Archive), ("main.rs", Kind::Text), ("Makefile", Kind::Text), ("a.docx", Kind::Other), ("noext", Kind::Other)] {
            assert_eq!(of(name), kind, "{name}");
        }
    }

    #[test]
    fn reads_text_in_its_encodings() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhola").as_deref(), Some("hola"));
        assert_eq!(decode_text(b"\xFF\xFEh\0i\0").as_deref(), Some("hi"));
        assert_eq!(decode_text(b"\xFE\xFF\0h\0i").as_deref(), Some("hi"));
        assert_eq!(decode_text(b"a\xF1o").as_deref(), Some("año"));
        assert_eq!(decode_text(b"MZ\x90\0\x03"), None);
    }

    #[test]
    fn writes_sizes() {
        assert_eq!([0, 999, 1000, 1536, 10 << 20, 3 << 30].map(size_text), ["0 bytes", "999 bytes", "0.98 KB", "1.50 KB", "10.0 MB", "3.00 GB"]);
    }

    #[test]
    fn finds_the_size_of_a_drawing() {
        assert_eq!(svg_size("<?xml?><svg xmlns=\"x\" width=\"20px\" height='10'>"), Some((20., 10.)));
        assert_eq!(svg_size("<svg stroke-width=\"2\" width=\"100%\" viewBox=\"0 0 30 40\">"), Some((30., 40.)));
        assert_eq!(svg_size("<svg>"), None);
        assert_eq!(svg_size("<svg width=“100” height=“50”>"), None);
    }

    #[test]
    fn zooms_around_the_pointer() {
        assert_eq!(fit((4000., 1000.), (800., 600.)), (800., 200.));
        assert_eq!(fit((10., 10.), (800., 600.)), (10., 10.));
        assert_eq!(zoom_at((0., 0.), (100., 50.), 2.), (-100., -50.));
        assert_eq!(clamp_pan((500., 5.), (1000., 100.), (600., 400.)), (200., 0.));
    }

    #[test]
    fn breaks_long_lines() {
        let lines = vec!["ab cd efgh".to_string(), String::new(), "ñ中中".to_string()];
        let got: Vec<&str> = rows(&lines, 4).into_iter().map(|(l, a, b)| &lines[l][a..b]).collect();
        assert_eq!(got, ["ab ", "cd ", "efgh", "", "ñ中", "中"]);
    }

    #[test]
    fn walks_round_the_list_without_the_deleted() {
        let gone = [false, true, false, false];
        assert_eq!(step(0, 1, &gone), Some(2));
        assert_eq!(step(0, -1, &gone), Some(3));
        assert_eq!(step(3, 1, &gone), Some(0));
        assert_eq!(step(1, 1, &gone), Some(2));
        assert_eq!(step(1, -1, &gone), Some(0));
        assert_eq!(step(0, 1, &[true]), None);
    }
}
