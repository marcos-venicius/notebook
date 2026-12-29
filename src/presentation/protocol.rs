//! The `notebook://` protocol, which serves the page and its assets from the
//! binary. Nothing is read from disk and nothing else is reachable.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use super::i18n::{self, Strings};
use super::shortcuts;
use crate::application::settings::{Language, Theme};
use crate::domain::images::{file_of, mime_of};
use crate::domain::link::decoded;
use crate::domain::places::expanded;

/// The scheme the webview loads the page from.
pub const SCHEME: &str = "notebook";

/// Where the protocol's addresses start.
const ORIGIN: &str = "notebook://localhost";

/// The address of `path` (which starts with `/`) on the protocol.
#[must_use]
pub fn url(path: &str) -> String {
    format!("{ORIGIN}{path}")
}

/// The page, before [`shell`] fills it in.
const TEMPLATE: &str = include_str!("page/index.html");

/// Every asset: its path, its content type and its bytes.
const ASSETS: &[(&str, &str, &[u8])] = &[
    ("/dom/app.js", JS, include_bytes!("page/dom/app.js")),
    ("/dom/ask.js", JS, include_bytes!("page/dom/ask.js")),
    ("/dom/bar.js", JS, include_bytes!("page/dom/bar.js")),
    ("/dom/blocks.js", JS, include_bytes!("page/dom/blocks.js")),
    ("/dom/closing.js", JS, include_bytes!("page/dom/closing.js")),
    (
        "/dom/conflicts.js",
        JS,
        include_bytes!("page/dom/conflicts.js"),
    ),
    ("/dom/editor.js", JS, include_bytes!("page/dom/editor.js")),
    ("/dom/manager.js", JS, include_bytes!("page/dom/manager.js")),
    ("/dom/marked.js", JS, include_bytes!("page/dom/marked.js")),
    ("/dom/menu.js", JS, include_bytes!("page/dom/menu.js")),
    ("/dom/modal.js", JS, include_bytes!("page/dom/modal.js")),
    ("/dom/opener.js", JS, include_bytes!("page/dom/opener.js")),
    ("/dom/table.js", JS, include_bytes!("page/dom/table.js")),
    ("/dom/tabs.js", JS, include_bytes!("page/dom/tabs.js")),
    ("/dom/picture.js", JS, include_bytes!("page/dom/picture.js")),
    ("/lib/images.js", JS, include_bytes!("page/lib/images.js")),
    ("/lib/unused.js", JS, include_bytes!("page/lib/unused.js")),
    ("/dom/viewer.js", JS, include_bytes!("page/dom/viewer.js")),
    ("/lib/viewer.js", JS, include_bytes!("page/lib/viewer.js")),
    ("/dom/welcome.js", JS, include_bytes!("page/dom/welcome.js")),
    (
        "/fonts/inter-latin-ext.woff2",
        WOFF2,
        include_bytes!("page/fonts/inter-latin-ext.woff2"),
    ),
    (
        "/fonts/inter-latin.woff2",
        WOFF2,
        include_bytes!("page/fonts/inter-latin.woff2"),
    ),
    (
        "/fonts/jetbrains-mono-latin-ext.woff2",
        WOFF2,
        include_bytes!("page/fonts/jetbrains-mono-latin-ext.woff2"),
    ),
    (
        "/fonts/jetbrains-mono-latin.woff2",
        WOFF2,
        include_bytes!("page/fonts/jetbrains-mono-latin.woff2"),
    ),
    (
        "/fonts/literata-latin-ext-italic.woff2",
        WOFF2,
        include_bytes!("page/fonts/literata-latin-ext-italic.woff2"),
    ),
    (
        "/fonts/literata-latin-ext.woff2",
        WOFF2,
        include_bytes!("page/fonts/literata-latin-ext.woff2"),
    ),
    (
        "/fonts/literata-latin-italic.woff2",
        WOFF2,
        include_bytes!("page/fonts/literata-latin-italic.woff2"),
    ),
    (
        "/fonts/literata-latin.woff2",
        WOFF2,
        include_bytes!("page/fonts/literata-latin.woff2"),
    ),
    ("/lib/bar.js", JS, include_bytes!("page/lib/bar.js")),
    ("/lib/blocks.js", JS, include_bytes!("page/lib/blocks.js")),
    ("/lib/closing.js", JS, include_bytes!("page/lib/closing.js")),
    ("/lib/format.js", JS, include_bytes!("page/lib/format.js")),
    ("/lib/frozen.js", JS, include_bytes!("page/lib/frozen.js")),
    ("/lib/i18n.js", JS, include_bytes!("page/lib/i18n.js")),
    ("/lib/keys.js", JS, include_bytes!("page/lib/keys.js")),
    ("/lib/lists.js", JS, include_bytes!("page/lib/lists.js")),
    ("/lib/look.js", JS, include_bytes!("page/lib/look.js")),
    ("/lib/menu.js", JS, include_bytes!("page/lib/menu.js")),
    ("/lib/note.js", JS, include_bytes!("page/lib/note.js")),
    ("/lib/private.js", JS, include_bytes!("page/lib/private.js")),
    (
        "/lib/questions.js",
        JS,
        include_bytes!("page/lib/questions.js"),
    ),
    ("/lib/replace.js", JS, include_bytes!("page/lib/replace.js")),
    ("/lib/search.js", JS, include_bytes!("page/lib/search.js")),
    (
        "/lib/shortcuts.js",
        JS,
        include_bytes!("page/lib/shortcuts.js"),
    ),
    (
        "/google.png",
        "image/png",
        include_bytes!("page/google.png"),
    ),
    ("/lib/sync.js", JS, include_bytes!("page/lib/sync.js")),
    ("/lib/table.js", JS, include_bytes!("page/lib/table.js")),
    ("/lib/tabs.js", JS, include_bytes!("page/lib/tabs.js")),
    (
        "/lib/transfer.js",
        JS,
        include_bytes!("page/lib/transfer.js"),
    ),
    ("/lib/tree.js", JS, include_bytes!("page/lib/tree.js")),
    ("/dom/columns.js", JS, include_bytes!("page/dom/columns.js")),
    ("/dom/helix.js", JS, include_bytes!("page/dom/helix.js")),
    ("/dom/find.js", JS, include_bytes!("page/dom/find.js")),
    ("/dom/gate.js", JS, include_bytes!("page/dom/gate.js")),
    ("/dom/icons.js", JS, include_bytes!("page/dom/icons.js")),
    ("/dom/help.js", JS, include_bytes!("page/dom/help.js")),
    (
        "/dom/settings.js",
        JS,
        include_bytes!("page/dom/settings.js"),
    ),
    ("/lib/code.js", JS, include_bytes!("page/lib/code.js")),
    (
        "/lib/languages.js",
        JS,
        include_bytes!("page/lib/languages.js"),
    ),
    ("/lib/columns.js", JS, include_bytes!("page/lib/columns.js")),
    ("/lib/find.js", JS, include_bytes!("page/lib/find.js")),
    ("/lib/helix.js", JS, include_bytes!("page/lib/helix.js")),
    ("/lib/mode.js", JS, include_bytes!("page/lib/mode.js")),
    ("/lib/help.js", JS, include_bytes!("page/lib/help.js")),
    ("/lib/words.js", JS, include_bytes!("page/lib/words.js")),
    ("/lib/zoom.js", JS, include_bytes!("page/lib/zoom.js")),
    (
        "/dom/scroller.js",
        JS,
        include_bytes!("page/dom/scroller.js"),
    ),
    (
        "/lib/scrolling.js",
        JS,
        include_bytes!("page/lib/scrolling.js"),
    ),
    ("/style.css", CSS, include_bytes!("page/style.css")),
    (
        "/vendor/codemirror.js",
        JS,
        include_bytes!("page/vendor/codemirror.js"),
    ),
];

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const WOFF2: &str = "font/woff2";

/// An answer to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// The HTTP status.
    pub status: u16,
    /// The content type.
    pub mime: &'static str,
    /// The content.
    pub body: Cow<'static, [u8]>,
}

/// What an image may do, which is nothing: an SVG is a document too.
pub const IMAGE_POLICY: &str =
    "default-src 'none'; img-src data:; style-src 'unsafe-inline'; sandbox";

/// The paths of every asset, for tests that compare them with the files.
pub fn asset_paths() -> impl Iterator<Item = &'static str> {
    ASSETS.iter().map(|(path, _, _)| *path)
}

/// A word nobody can guess, new at every call, from the randomness the
/// standard library seeds its maps with.
#[must_use]
pub fn nonce() -> String {
    let word = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", word(), word())
}

/// The page for `language` and `theme`, with the interface text in it, so it
/// is complete before any script runs. Only styles that carry `nonce` are let
/// into it, besides the stylesheet.
#[must_use]
pub fn shell(language: Language, theme: Theme, nonce: &str) -> String {
    let theme = theme
        .attribute()
        .map(|name| format!(" data-theme=\"{name}\""))
        .unwrap_or_default();
    TEMPLATE
        .replace("'nonce-NONCE'", &format!("'nonce-{nonce}'"))
        .replace("content=\"NONCE\"", &format!("content=\"{nonce}\""))
        .replacen(
            "<html lang=\"en-US\">",
            &format!("<html lang=\"{}\"{theme}>", language.tag()),
            1,
        )
        .replacen(
            "id=\"strings\">{}<",
            &format!("id=\"strings\">{}<", script_safe(i18n::source(language))),
            1,
        )
        .replacen(
            "id=\"block-names\">{}<",
            &format!("id=\"block-names\">{}<", script_safe(&block_names())),
            1,
        )
        .replacen(
            "id=\"shortcuts\">[]<",
            &format!("id=\"shortcuts\">{}<", script_safe(shortcuts::SOURCE)),
            1,
        )
        .replacen(
            "<span>VERSION</span>",
            concat!("<span>", env!("CARGO_PKG_VERSION"), "</span>"),
            1,
        )
}

/// The names of each block in every language, as JSON: whichever the
/// interface's, a block is found by any of them (FR-14).
fn block_names() -> String {
    let languages = [Language::EnUs, Language::PtBr].map(Strings::new);
    let names: BTreeMap<&str, Vec<&str>> = languages[0]
        .keys()
        .filter_map(|key| Some((key, key.strip_prefix("blocks.")?)))
        .map(|(key, block)| (block, languages.iter().map(|one| one.text(key)).collect()))
        .collect();
    serde_json::json!(names).to_string()
}

/// JSON that cannot end the `<script>` element holding it: every `<` is
/// written as the escape `\u003c`, which only occurs inside JSON strings.
fn script_safe(json: &str) -> String {
    json.replace('<', "\\u003c")
}

const fn not_found() -> Response {
    Response {
        status: 404,
        mime: "text/plain; charset=utf-8",
        body: Cow::Borrowed(b"not found"),
    }
}

/// The answer to a request for `path`: the page (`shell`) at the root, an
/// asset, or 404.
#[must_use]
pub fn serve(path: &str, shell: &str) -> Response {
    if path == "/" || path == "/index.html" {
        return Response {
            status: 200,
            mime: HTML,
            body: Cow::Owned(shell.as_bytes().to_vec()),
        };
    }
    ASSETS
        .iter()
        .find(|(asset, _, _)| *asset == path)
        .map_or(not_found(), |(_, mime, bytes)| Response {
            status: 200,
            mime,
            body: Cow::Borrowed(bytes),
        })
}

/// The folders that the addresses of images are read from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// The notes folder.
    pub root: PathBuf,
    /// The user's home folder, which `~` stands for.
    pub home: PathBuf,
}

/// The answer to a request for the image that `query` says: its `address`, as
/// a note has it, and the `folder` of the note, as the page knows it. Only what
/// `read` gives that is an image is served (FR-83).
#[must_use]
pub fn image(
    query: &str,
    places: &Places,
    read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
) -> Response {
    let value = |name: &str| {
        let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        let (_, value) = pairs.into_iter().find(|(key, _)| *key == name)?;
        decoded(value)
    };
    let bytes = value("folder")
        .zip(value("address"))
        .and_then(|(folder, address)| {
            let folder = expanded(&folder, &places.home).unwrap_or(places.root.join(folder));
            file_of(&places.root, &folder, &address)
        })
        .and_then(|file| read(&file).ok());
    match bytes.map(|bytes| (mime_of(&bytes), bytes)) {
        Some((Some(mime), bytes)) => Response {
            status: 200,
            mime,
            body: Cow::Owned(bytes),
        },
        _ => not_found(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_read_from_the_folder_of_its_note() {
        let places = Places {
            root: "/home/ana/Notes".into(),
            home: "/home/ana".into(),
        };
        let png = b"\x89PNG\r\n\x1a\n";
        let asked = |query: &str, held: &[u8]| {
            let mut path = None;
            let response = image(query, &places, |file| {
                path = Some(file.to_owned());
                Ok(held.to_vec())
            });
            (path, response.status, response.mime)
        };
        for (query, path) in [
            (
                "folder=&address=notebook%3A%2F%2Fa.png",
                "/home/ana/Notes/.images/a.png",
            ),
            (
                "folder=b%20c&address=..%2Fa%2520d.png",
                "/home/ana/Notes/a d.png",
            ),
            ("folder=~%2Fx&address=a%26b.png", "/home/ana/x/a&b.png"),
        ] {
            assert_eq!(asked(query, png), (Some(path.into()), 200, "image/png"));
        }
        let (path, status, _) = asked("folder=&address=a.png", b"text");
        assert_eq!((path.is_some(), status), (true, 404), "no image");
        for query in [
            "",
            "folder=",
            "address=a.png",
            "folder=&address=https%3A%2F%2Fa.b",
        ] {
            assert_eq!(asked(query, png).0, None, "{query}");
            assert_eq!(asked(query, png).1, 404, "{query}");
        }
        let gone = image("folder=&address=a.png", &places, |_| {
            Err(io::ErrorKind::NotFound.into())
        });
        assert_eq!(gone, not_found());
    }

    fn strings(page: &str) -> serde_json::Value {
        json(page, "strings")
    }

    /// The JSON in the script called `id`.
    fn json(page: &str, id: &str) -> serde_json::Value {
        let start = &format!("id=\"{id}\">");
        let from = page.find(start).unwrap() + start.len();
        let to = from + page[from..].find("</script>").unwrap();
        serde_json::from_str(&page[from..to]).unwrap()
    }

    #[test]
    fn urls() {
        assert_eq!(url("/"), "notebook://localhost/");
        assert_eq!(url("/style.css"), "notebook://localhost/style.css");
    }

    #[test]
    fn the_policy_allows_only_the_apps_own_files() {
        let start = "content=\"default-src";
        let from = TEMPLATE.find(start).unwrap() + "content=\"".len();
        let policy = &TEMPLATE[from..from + TEMPLATE[from..].find('"').unwrap()];
        assert_eq!(
            policy,
            "default-src 'none'; script-src notebook:; style-src notebook: 'nonce-NONCE'; \
             font-src notebook:; img-src notebook: https: http:; \
             connect-src 'none'; form-action 'none'; base-uri 'none'"
        );
    }

    #[test]
    fn the_shell_carries_language_theme_and_text() {
        let page = shell(Language::PtBr, Theme::SerenoDark, "abc");
        assert!(page.contains("<html lang=\"pt-BR\" data-theme=\"sereno-dark\">"));
        assert_eq!(strings(&page)["note.untitled"], "Sem título");
    }

    #[test]
    fn the_shell_carries_the_version() {
        let page = shell(Language::EnUs, Theme::System, "abc");
        let version = concat!("<span>", env!("CARGO_PKG_VERSION"), "</span></p>");
        assert_eq!(page.matches(version).count(), 1);
        assert!(!page.contains("VERSION"));
    }

    #[test]
    fn the_shell_carries_the_blocks_names_in_every_language() {
        let names = json(&shell(Language::EnUs, Theme::System, "abc"), "block-names");
        assert_eq!(names["table"], serde_json::json!(["Table", "Tabela"]));
        assert_eq!(names["quote"], serde_json::json!(["Quote", "Citação"]));
        assert!(names.get("untitled").is_none());
        assert!(names.get("note.untitled").is_none());
    }

    #[test]
    fn the_system_theme_sets_no_attribute() {
        let page = shell(Language::EnUs, Theme::System, "abc");
        assert!(page.contains("<html lang=\"en-US\">"));
        assert!(!page.contains("data-theme"));
        assert_eq!(strings(&page)["note.untitled"], "Untitled");
    }

    #[test]
    fn the_nonce_is_in_the_policy_and_where_the_page_reads_it() {
        let page = shell(Language::EnUs, Theme::System, "abc");
        assert!(page.contains("style-src notebook: 'nonce-abc';"));
        assert!(page.contains("<meta name=\"style-nonce\" content=\"abc\" />"));
    }

    #[test]
    fn a_nonce_is_long_and_never_the_same() {
        let first = nonce();
        assert_eq!(first.len(), 32);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, nonce());
        assert_ne!(first[..16], first[16..]);
    }

    #[test]
    fn json_cannot_close_its_script() {
        assert_eq!(
            script_safe(r#"{"a":"</script>"}"#),
            r#"{"a":"\u003c/script>"}"#
        );
    }

    #[test]
    fn serves_the_page_at_the_root() {
        for path in ["/", "/index.html"] {
            let response = serve(path, "<p>page</p>");
            assert_eq!((response.status, response.mime), (200, HTML));
            assert_eq!(&*response.body, b"<p>page</p>");
        }
    }

    #[test]
    fn serves_assets_with_their_types() {
        let response = serve("/style.css", "");
        assert_eq!((response.status, response.mime), (200, CSS));
        assert_eq!(&*response.body, include_bytes!("page/style.css"));
        assert_eq!(serve("/dom/app.js", "").mime, JS);
        assert_eq!(serve("/fonts/literata-latin.woff2", "").mime, WOFF2);
    }

    #[test]
    fn anything_else_is_not_found() {
        for path in ["/nope.js", "/../Cargo.toml", "/etc/passwd", ""] {
            let response = serve(path, "page");
            assert_eq!(response.status, 404, "{path}");
            assert_eq!(&*response.body, b"not found");
        }
    }
}
