//! The links in a note (FR-08).

use super::names::note_name;

/// What opens in the browser or in the mail program. Nothing else leaves
/// Notebook, whatever a note says: not a file, a program or another scheme.
const WEB_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// Whether `address` is one the desktop is asked to open.
#[must_use]
pub fn is_web_address(address: &str) -> bool {
    address.split_once(':').is_some_and(|(scheme, rest)| {
        !rest.is_empty()
            && WEB_SCHEMES
                .iter()
                .any(|web| scheme.eq_ignore_ascii_case(web))
    })
}

/// The path of the note `address` links to, or none when it is not a note's.
/// `%20` and the like are what they stand for, and a part of the note named
/// after `#` is left out.
#[must_use]
pub fn note_path(address: &str) -> Option<String> {
    let path = address.split('#').next()?;
    let path = decoded(path)?;
    (!path.contains("://") && note_name(&path).is_some()).then_some(path)
}

/// `text` with each `%` and two hexadecimal digits as the byte they say. None
/// when that is not text.
#[must_use]
pub fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after
            .get(..2)
            .filter(|digits| first == b'%' && digits.iter().all(u8::is_ascii_hexdigit))
            .and_then(|digits| u8::from_str_radix(str::from_utf8(digits).ok()?, 16).ok());
        bytes.push(code.unwrap_or(first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_to_notes() {
        for (address, path) in [
            ("b.md", "b.md"),
            ("../a/b.md#part", "../a/b.md"),
            ("p%C3%A3o%20doce.md", "pão doce.md"),
            ("100%.md", "100%.md"),
            ("%zz%+1.md", "%zz%+1.md"),
            ("Dog: shots.md", "Dog: shots.md"),
        ] {
            assert_eq!(note_path(address).as_deref(), Some(path));
        }
        for address in ["b.txt", "#part", "", "%ff.md", "file:///a.md", "x%"] {
            assert_eq!(note_path(address), None, "{address}");
        }
    }

    #[test]
    fn web_addresses() {
        for address in [
            "http://a.b",
            "https://a.b/c?d#e",
            "HTTPS://a.b",
            "mailto:a@b.c",
        ] {
            assert!(is_web_address(address), "{address}");
        }
    }

    #[test]
    fn anything_else_stays_closed() {
        for address in [
            "",
            "https",
            "https:",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "vscode://x",
            "other note.md",
            "folder/https://a.b",
            "--help",
        ] {
            assert!(!is_web_address(address), "{address}");
        }
    }
}
