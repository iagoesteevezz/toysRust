//! The part of Markdown that is usually written: headings, lists, quotes, code, tables, rules and
//! emphasis, code and links inside the text. Pictures show their description and HTML is left out.

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub link: Option<String>,
    /// The source of a picture shown by its description.
    pub image: Option<String>,
}

/// Text without its marks, and the pieces of it that look different. Offsets are in UTF-16 units,
/// as DirectWrite counts them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rich {
    pub text: String,
    pub spans: Vec<Span>,
}

#[derive(PartialEq, Debug)]
pub enum Block {
    Heading(u8, Rich),
    Paragraph(Rich),
    /// Depth, bullet or number, text.
    Item(u8, String, Rich),
    Quote(Rich),
    Code(String, Vec<String>),
    /// Rows of cells; the first one is the header.
    Table(Vec<Vec<Rich>>),
    Rule,
}

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Styles inside styles. Each level takes stack; nobody writes this many.
const DEEPEST: usize = 32;

fn inline_into(s: &str, out: &mut Rich, style: &Span, depth: usize) {
    let mut plain = String::new();
    let mut i = 0;
    let push = |out: &mut Rich, text: &str, style: &Span| {
        if text.is_empty() {
            return;
        }
        let start = units(&out.text);
        out.text += text;
        let span = Span { start, end: units(&out.text), ..style.clone() };
        if span.bold || span.italic || span.code || span.strike || span.link.is_some() {
            out.spans.push(span);
        }
    };
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().unwrap();
        // Text up to the closing mark, which must not be preceded by a space.
        let inside = |mark: &str| {
            let body = rest.strip_prefix(mark)?;
            if body.starts_with(char::is_whitespace) {
                return None;
            }
            let end = body.match_indices(mark).map(|(n, _)| n).find(|&n| n > 0 && !body[..n].ends_with(char::is_whitespace))?;
            Some((&body[..end], 2 * mark.len() + end))
        };
        // `[text](target)`
        let linked = |from: &str| {
            let body = from.strip_prefix('[')?;
            let mut depth = 0;
            let close = body.char_indices().find(|&(_, c)| {
                depth += (c == '[') as i32 - (c == ']') as i32;
                depth < 0
            })?.0;
            let target = body[close + 1..].strip_prefix('(')?;
            let end = target.find(')')?;
            Some((body[..close].to_string(), target[..end].split_whitespace().next().unwrap_or("").to_string(), 1 + close + 2 + end + 1))
        };
        let found: Option<(String, Span, usize, bool)> = match c {
            '\\' => {
                if let Some(next) = rest[1..].chars().next().filter(char::is_ascii_punctuation) {
                    plain.push(next);
                    i += 2;
                    continue;
                }
                None
            }
            '`' => {
                let ticks = &rest[..rest.len() - rest.trim_start_matches('`').len()];
                let found = rest[ticks.len()..].find(ticks).map(|n| (rest[ticks.len()..ticks.len() + n].to_string(), Span { code: true, ..style.clone() }, 2 * ticks.len() + n, false));
                if found.is_none() {
                    plain += ticks;
                    i += ticks.len();
                    continue;
                }
                found
            }
            '*' | '_' | '~' => {
                // Underscores inside a word are part of it.
                let in_word = c == '_' && s[..i].ends_with(char::is_alphanumeric);
                let double = if c == '~' { "~~" } else if c == '*' { "**" } else { "__" };
                if in_word {
                    None
                } else if let Some((body, len)) = inside(double) {
                    let span = if c == '~' { Span { strike: true, ..style.clone() } } else { Span { bold: true, ..style.clone() } };
                    Some((body.to_string(), span, len, true))
                } else if c != '~' {
                    inside(&double[..1]).map(|(body, len)| (body.to_string(), Span { italic: true, ..style.clone() }, len, true))
                } else {
                    None
                }
            }
            '!' => linked(&rest[1..]).map(|(alt, url, len)| (format!("🖼 {alt}"), Span { italic: true, image: Some(url), ..style.clone() }, len + 1, false)),
            '[' => linked(rest).map(|(text, url, len)| (text, Span { link: Some(url), ..style.clone() }, len, true)),
            '<' => rest.find('>').map(|end| {
                let body = &rest[1..end];
                if body.starts_with("http://") || body.starts_with("https://") || body.starts_with("mailto:") {
                    (body.to_string(), Span { link: Some(body.to_string()), ..style.clone() }, end + 1, false)
                } else if body.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!') {
                    // An HTML tag.
                    (String::new(), style.clone(), end + 1, false)
                } else {
                    ("<".to_string(), style.clone(), 1, false)
                }
            }),
            _ => None,
        };
        match found {
            Some((body, span, len, nested)) => {
                push(out, &std::mem::take(&mut plain), style);
                if nested && depth < DEEPEST { inline_into(&body, out, &span, depth + 1) } else { push(out, &body, &span) }
                i += len;
            }
            None => {
                plain.push(c);
                i += c.len_utf8();
            }
        }
    }
    push(out, &plain, style);
}

pub fn inline(s: &str) -> Rich {
    let mut out = Rich::default();
    inline_into(s, &mut out, &Span::default(), 0);
    out
}

/// `- x`, `* x`, `+ x`, `3. x`: the sign to show and the rest.
fn item(s: &str) -> Option<(String, &str)> {
    for sign in ["- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(sign) {
            return Some(match rest.get(..4) {
                Some("[ ] ") => ("☐".into(), &rest[4..]),
                Some("[x] " | "[X] ") => ("☑".into(), &rest[4..]),
                _ => ("•".into(), rest),
            });
        }
    }
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = s[digits..].strip_prefix(". ").or_else(|| s[digits..].strip_prefix(") "))?;
    (digits > 0 && digits < 10).then(|| (format!("{}.", &s[..digits]), rest))
}

fn rule(s: &str) -> bool {
    let marks: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_'].iter().any(|m| marks.chars().all(|c| c == *m))
}

fn cells(s: &str) -> Vec<&str> {
    s.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(str::trim).collect()
}

fn table_rule(s: &str) -> bool {
    s.contains('-') && s.contains('|') && s.chars().all(|c| "|-: \t".contains(c))
}

pub fn parse(text: &str) -> Vec<Block> {
    let lines: Vec<String> = text.lines().map(|l| l.replace('\t', "    ")).collect();
    let mut out = vec![];
    // The paragraph or quote being gathered.
    let (mut held, mut quoted) = (String::new(), false);
    let flush = |out: &mut Vec<Block>, held: &mut String, quoted: bool| {
        if !held.is_empty() {
            let rich = inline(&std::mem::take(held));
            out.push(if quoted { Block::Quote(rich) } else { Block::Paragraph(rich) });
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].as_str();
        let (bare, indent) = (line.trim(), line.len() - line.trim_start().len());
        i += 1;
        if let Some(fence) = ["```", "~~~"].iter().find(|f| bare.starts_with(**f)) {
            flush(&mut out, &mut held, quoted);
            let language = bare.trim_start_matches(&fence[..1]).trim().to_string();
            let mut code = vec![];
            while i < lines.len() && !lines[i].trim_start().starts_with(fence) {
                let cut = indent.min(lines[i].len() - lines[i].trim_start().len());
                code.push(lines[i][lines[i].floor_char_boundary(cut)..].to_string());
                i += 1;
            }
            i += 1;
            out.push(Block::Code(language, code));
            continue;
        }
        let hashes = bare.len() - bare.trim_start_matches('#').len();
        if bare.is_empty() {
            flush(&mut out, &mut held, quoted);
        } else if (1..=6).contains(&hashes) && bare[hashes..].starts_with(' ') {
            flush(&mut out, &mut held, quoted);
            out.push(Block::Heading(hashes as u8, inline(bare[hashes..].trim().trim_end_matches('#').trim_end())));
        } else if !held.is_empty() && !quoted && (bare.chars().all(|c| c == '=') || bare.chars().all(|c| c == '-')) {
            out.push(Block::Heading(if bare.starts_with('=') { 1 } else { 2 }, inline(&std::mem::take(&mut held))));
        } else if rule(bare) {
            flush(&mut out, &mut held, quoted);
            out.push(Block::Rule);
        } else if let Some((sign, rest)) = item(line.trim_start()) {
            flush(&mut out, &mut held, quoted);
            let mut body = rest.to_string();
            // Lines indented under an item belong to it.
            while i < lines.len() && lines[i].starts_with("  ") && !lines[i].trim().is_empty() && item(lines[i].trim_start()).is_none() && !lines[i].trim_start().starts_with("```") {
                body = format!("{body} {}", lines[i].trim());
                i += 1;
            }
            out.push(Block::Item((indent / 2).min(6) as u8, sign, inline(&body)));
        } else if bare.contains('|') && i < lines.len() && table_rule(&lines[i]) {
            flush(&mut out, &mut held, quoted);
            let mut rows = vec![cells(bare).into_iter().map(inline).collect::<Vec<_>>()];
            i += 1;
            while i < lines.len() && lines[i].contains('|') {
                rows.push(cells(&lines[i]).into_iter().map(inline).collect());
                i += 1;
            }
            out.push(Block::Table(rows));
        } else if let Some(rest) = bare.strip_prefix('>') {
            if !quoted {
                flush(&mut out, &mut held, quoted);
            }
            quoted = true;
            let rest = rest.trim_start_matches(['>', ' ']);
            if rest.is_empty() {
                flush(&mut out, &mut held, quoted);
            } else {
                held = if held.is_empty() { rest.into() } else { format!("{held} {rest}") };
            }
        } else if line.starts_with("    ") && held.is_empty() {
            let mut code = vec![line[4..].to_string()];
            while i < lines.len() && lines[i].starts_with("    ") {
                code.push(lines[i][4..].to_string());
                i += 1;
            }
            out.push(Block::Code(String::new(), code));
        } else {
            if quoted && held.is_empty() {
                quoted = false;
            }
            // Two spaces or a backslash at the end break the line.
            let hard = line.ends_with("  ") || line.ends_with('\\');
            held += bare.trim_end_matches('\\');
            held.push(if hard { '\n' } else { ' ' });
        }
    }
    flush(&mut out, &mut held, quoted);
    // The separators added after the last line of each block.
    for b in &mut out {
        if let Block::Paragraph(r) | Block::Quote(r) | Block::Heading(_, r) = b {
            r.text.truncate(r.text.trim_end().len());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> Rich {
        Rich { text: s.into(), spans: vec![] }
    }

    #[test]
    fn splits_into_blocks() {
        let got = parse("# Title #\n\none\ntwo\n\n- [x] a\n  more\n  2. b\n\n> q\n> r\n\n```rs\nfn x() {}\n```\n---\n|a|b|\n|-|:-|\n|1|2|\nSub\n---\n");
        assert_eq!(got, vec![
            Block::Heading(1, plain("Title")),
            Block::Paragraph(plain("one two")),
            Block::Item(0, "☑".into(), plain("a more")),
            Block::Item(1, "2.".into(), plain("b")),
            Block::Quote(plain("q r")),
            Block::Code("rs".into(), vec!["fn x() {}".into()]),
            Block::Rule,
            Block::Table(vec![vec![plain("a"), plain("b")], vec![plain("1"), plain("2")]]),
            Block::Heading(2, plain("Sub")),
        ]);
    }

    #[test]
    fn odd_spaces_and_endless_nesting_do_no_harm() {
        assert_eq!(parse("\u{3000}\u{3000}你好"), [Block::Paragraph(plain("你好"))]);
        assert_eq!(parse(" ```\n\u{a0}x\n ```"), [Block::Code(String::new(), vec!["\u{a0}x".into()])]);
        assert!(!inline(&("[".repeat(3000) + &"](x)".repeat(3000))).text.is_empty());
    }

    #[test]
    fn styles_inside_the_text() {
        let got = inline("á **b _c_** `*d*` [e](http://x \"t\") f_g_h 2 * 3 \\* <br>");
        assert_eq!(got.text, "á b c *d* e f_g_h 2 * 3 * ");
        let at = |start, end| Span { start, end, ..Default::default() };
        assert_eq!(got.spans, vec![
            Span { bold: true, ..at(2, 4) },
            Span { bold: true, italic: true, ..at(4, 5) },
            Span { code: true, ..at(6, 9) },
            Span { link: Some("http://x".into()), ..at(10, 11) },
        ]);
    }

    #[test]
    fn survives_unclosed_marks() {
        for s in ["**", "`a", "[x](", "![", "<", "\\", "~~x", "a * b _", "```\nx"] {
            parse(s);
        }
    }
}
