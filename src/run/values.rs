//! The Value Generator plugin: hashes, GUIDs, Base64 and escapes.
use crate::app::tr;
use windows::{Win32::Security::Cryptography::*, core::PCWSTR, core::w};

fn hash(algorithm: PCWSTR, data: &[u8], len: usize) -> Vec<u8> {
    let mut out = vec![0; len];
    unsafe {
        let mut handle = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut handle, algorithm, None, Default::default()).is_ok() {
            if BCryptHash(handle, None, data, &mut out).is_err() {
                out.clear();
            }
            let _ = BCryptCloseAlgorithmProvider(handle, 0);
        } else {
            out.clear();
        }
    }
    out
}

fn random() -> [u8; 16] {
    let mut out = [0; 16];
    let _ = unsafe { BCryptGenRandom(None, &mut out, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

fn guid_text(mut g: [u8; 16], version: u8) -> String {
    g[6] = g[6] & 0x0F | version << 4;
    g[8] = g[8] & 0x3F | 0x80;
    let h = hex(&g).to_lowercase();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// `ns:DNS`, `ns:URL`, `ns:OID`, `ns:X500` or a GUID.
fn namespace(text: &str) -> Option<[u8; 16]> {
    let known = match text.to_ascii_uppercase().as_str() {
        "NS:DNS" => "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
        "NS:URL" => "6ba7b811-9dad-11d1-80b4-00c04fd430c8",
        "NS:OID" => "6ba7b812-9dad-11d1-80b4-00c04fd430c8",
        "NS:X500" => "6ba7b814-9dad-11d1-80b4-00c04fd430c8",
        _ => text,
    };
    let digits: String = known.chars().filter(|c| !matches!(c, '-' | '{' | '}')).collect();
    let n = u128::from_str_radix(&digits, 16).ok().filter(|_| digits.len() == 32)?;
    Some(n.to_be_bytes())
}

pub fn guid(version: u8, args: &str, unix_ms: u64) -> Option<String> {
    let mut g = random();
    match version {
        1 => {
            // Time in 100 ns since 1582, with a random node.
            let t = unix_ms * 10_000 + 0x01B2_1DD2_1381_4000;
            g[..4].copy_from_slice(&(t as u32).to_be_bytes());
            g[4..6].copy_from_slice(&((t >> 32) as u16).to_be_bytes());
            g[6..8].copy_from_slice(&((t >> 48) as u16).to_be_bytes());
            g[10] |= 1;
        }
        3 | 5 => {
            let (ns, name) = args.split_once(' ')?;
            let mut data = namespace(ns)?.to_vec();
            data.extend_from_slice(name.as_bytes());
            let out = if version == 3 { hash(w!("MD5"), &data, 16) } else { hash(w!("SHA1"), &data, 20) };
            g.copy_from_slice(out.get(..16)?);
        }
        4 => {}
        7 => g[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]),
        _ => return None,
    }
    Some(guid_text(g, version))
}

fn base64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let (mut n, mut bits, mut out) = (0u32, 0, vec![]);
    for c in text.trim().trim_end_matches('=').bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        n = n << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

/// .NET's `Uri.EscapeDataString`; `keep` also stay, as in `WebUtility.UrlEncode`.
fn escape(text: &str, keep: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || keep.bytes().any(|k| k == b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn unescape(text: &str, plus: bool) -> String {
    let b = text.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())).flatten();
        match code {
            Some(c) => {
                out.push(c);
                i += 3;
            }
            None => {
                out.push(if plus && b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The commands, as suggested when nothing is typed: (keyword, what it does).
pub fn commands() -> [(&'static str, &'static str); 14] {
    [
        ("md5", "MD5"), ("sha1", "SHA1"), ("sha256", "SHA256"), ("sha384", "SHA384"), ("sha512", "SHA512"),
        ("guid", tr("A new GUID (also guidv1, v3, v5, v7)", "Un GUID nuevo (también guidv1, v3, v5, v7)")),
        ("base64", tr("Base64 encode", "Codificar en Base64")), ("base64d", tr("Base64 decode", "Descodificar Base64")),
        ("url", tr("URL encode", "Codificar URL")), ("urld", tr("URL decode", "Descodificar URL")),
        ("esc:data", tr("Escape a data string", "Escapar una cadena de datos")), ("uesc:data", tr("Unescape a data string", "Quitar el escape de datos")),
        ("esc:hex", tr("Escape a character", "Escapar un carácter")), ("uesc:hex", tr("Unescape a character", "Quitar el escape de un carácter")),
    ]
}

/// None if the text is not a command; `Err` explains what is wrong with it. `Ok` is (value, description).
pub fn compute(search: &str, unix_ms: u64) -> Option<Result<(String, String), String>> {
    let search = search.trim();
    let (command, content) = search.split_once(' ').map_or((search, ""), |(a, b)| (a, b.trim()));
    let command = command.to_ascii_lowercase();
    let need = |made: &dyn Fn() -> Option<String>, what: &str| {
        if content.is_empty() {
            return Err(tr("Type the text after the command", "Escriba el texto tras el comando").to_string());
        }
        made().map(|v| (v, what.to_string())).ok_or_else(|| format!("{} {content}", tr("Not valid:", "No válido:")))
    };
    let digest = |name: &str, alg: PCWSTR, len| need(&|| Some(hex(&hash(alg, content.as_bytes(), len))), &format!("{name} hash"));
    Some(match command.as_str() {
        "md5" => digest("MD5", w!("MD5"), 16),
        "sha1" => digest("SHA1", w!("SHA1"), 20),
        "sha256" => digest("SHA256", w!("SHA256"), 32),
        "sha384" => digest("SHA384", w!("SHA384"), 48),
        "sha512" => digest("SHA512", w!("SHA512"), 64),
        "base64" => need(&|| Some(base64(content.as_bytes())), "Base64"),
        "base64d" => need(&|| unbase64(content).map(|b| String::from_utf8_lossy(&b).into_owned()), "Base64"),
        "url" => need(&|| Some(escape(content, "-_.!*()").replace("%20", "+")), "URL"),
        "urld" => need(&|| Some(unescape(content, true)), "URL"),
        "esc:data" => need(&|| Some(escape(content, "-_.~")), "URI data"),
        "uesc:data" => need(&|| Some(unescape(content, false)), "URI data"),
        "esc:hex" => need(&|| (content.chars().count() == 1 && content.is_ascii()).then(|| format!("%{:02X}", content.as_bytes()[0])), "URI hex"),
        "uesc:hex" => need(&|| (content.len() == 3 && content.starts_with('%')).then(|| unescape(content, false)), "URI hex"),
        _ => {
            let rest = command.strip_prefix("guid").or_else(|| command.strip_prefix("uuid"))?;
            let version = if rest.is_empty() { Some(4) } else { rest.trim_start_matches('v').parse().ok() };
            version.and_then(|v| guid(v, content, unix_ms).map(|g| (g, format!("GUID v{v}")))).ok_or_else(|| tr("Versions 1, 3, 4, 5 and 7; 3 and 5 need a namespace (ns:DNS, ns:URL, ns:OID, ns:X500) and a name", "Versiones 1, 3, 4, 5 y 7; la 3 y la 5 necesitan un espacio de nombres (ns:DNS, ns:URL, ns:OID, ns:X500) y un nombre").to_string())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> String {
        compute(s, 0).unwrap().unwrap().0
    }

    #[test]
    fn known_values() {
        assert_eq!(r("md5 abc"), "900150983CD24FB0D6963F7D28E17F72");
        assert_eq!(r("sha1 abc"), "A9993E364706816ABA3E25717850C26C9CD0D89D");
        assert_eq!(r("sha256 abc"), "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD");
        assert_eq!(r("base64 hola mundo"), "aG9sYSBtdW5kbw==");
        assert_eq!(r("base64d aG9sYSBtdW5kbw=="), "hola mundo");
        assert_eq!(r("url a b&c"), "a+b%26c");
        assert_eq!(r("urld a+b%26c"), "a b&c");
        assert_eq!(r("esc:data a b~"), "a%20b~");
        assert_eq!(r("guidv5 ns:DNS python.org"), "886313e1-3b8a-5372-9b90-0c9aee199e5d");
        assert_eq!(r("guidv3 ns:DNS python.org"), "6fa459ea-ee8a-3ca4-894e-db77e160355e");
        assert_eq!(&r("guid")[14..15], "4");
        assert!(compute("hello", 0).is_none() && compute("md5", 0).unwrap().is_err() && compute("guidv9", 0).unwrap().is_err());
    }
}
