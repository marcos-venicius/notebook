//! A note opened and saved with no edits gives the same bytes (FR-12),
//! through the real files, over real and awkward Markdown.

use std::fs;
use std::path::{Path, PathBuf};

use notebook::application::notes::OpenNote;
use notebook::infrastructure::note_files::NoteFiles;

/// Awkward files, in code because git would convert their line endings.
const AWKWARD: &[(&str, &str)] = &[
    ("empty", ""),
    ("no newline at the end", "abc"),
    ("only blank lines", "\n\n\n"),
    ("CRLF", "# a\r\n\r\n- b\r\n"),
    ("CRLF with no newline at the end", "a\r\nb"),
    ("mixed line endings", "a\r\nb\nc\r\n"),
    ("only CR", "a\rb\rc"),
    ("spaces and tabs at the end of lines", "a  \nb\t \n   \n"),
    ("tabs for indentation", "\t- a\n\t\t- b\n"),
    ("unclosed marks", "**a\n*b `c\n[x](y\n<u>z\n"),
    (
        "marks inside words",
        "un*frigging*believable snake_case_name 2*3*4\n",
    ),
    ("setext headings", "T\n===\nU\n---\n"),
    ("raw HTML", "<div>\n<b>x</b>\n</div>\n\n<!-- c -->\n"),
    (
        "accents, combined and not, and emoji",
        "é e\u{301} 👩‍👩‍👧‍👦 日本\u{200b}\u{a0}\n",
    ),
    (
        "other line separators",
        "a\u{2028}b\u{2029}c\u{85}d\u{b}\u{c}\n",
    ),
    ("byte order mark", "\u{feff}# a\n"),
    ("byte order mark and CRLF", "\u{feff}# a\r\n"),
    (
        "uneven table",
        "|a|b|\n|-|:-:|\n|1|\n| x \\| y | `a|b` | z |\n",
    ),
    ("front matter", "---\ntitle: x\n---\n\ntext\n"),
    (
        "code block",
        "```rust\nlet a = \"**b**\";\n```\n\n    indented\n",
    ),
    (
        "images and references",
        "![i](j.png) [a][b]\n\n[b]: http://x 'y'\n",
    ),
    ("nested quotes and lists", "> - a\n>   1. b\n>      > c\n"),
    ("NUL", "a\0b\n"),
];

fn assert_round_trip(folder: &Path, name: &str, bytes: &[u8]) {
    let path = folder.join("note.md");
    fs::write(&path, bytes).unwrap();
    let mut note = OpenNote::open(&NoteFiles, &path, folder).unwrap();
    let text = note.saved_text().unwrap().to_owned();
    for text in [format!("{text}x"), text] {
        // Gone, so that what is read next was written by the save.
        fs::remove_file(&path).unwrap();
        note.save(&NoteFiles, text, folder, || unreachable!())
            .unwrap();
    }
    assert_eq!(fs::read(&path).unwrap(), bytes, "{name}");
}

#[test]
fn saving_with_no_edits_gives_the_same_bytes() {
    let folder = std::env::temp_dir().join(format!("notebook-notes-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for (name, text) in AWKWARD {
        assert_round_trip(&folder, name, text.as_bytes());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for name in ["REQUIREMENTS.md", "CLAUDE.md"] {
        let bytes = fs::read(root.join(name)).unwrap();
        assert_round_trip(&folder, name, &bytes);
    }
    fs::remove_dir_all(&folder).unwrap();
}
