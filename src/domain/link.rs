//! The links in a note (FR-08).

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

#[cfg(test)]
mod tests {
    use super::*;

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
