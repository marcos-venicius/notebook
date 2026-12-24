//! The names of notes and folders (FR-22, FR-23, FR-32).

/// The extension of every note's file.
pub const EXTENSION: &str = "md";

/// Why a name typed by the user cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// There is nothing in it.
    Empty,
    /// It starts with a dot: the note or folder would be hidden.
    Hidden,
    /// It has a `/`, which separates folders.
    Slash,
}

/// The first name that is not `taken`: `base`, `base 2`, `base 3` and so on.
pub fn first_free(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut number = 2_u64;
    while taken(&name) {
        name = format!("{base} {number}");
        number += 1;
    }
    name
}

/// The name of a folder, as the user typed it.
///
/// # Errors
///
/// When it cannot be used.
pub fn folder_name(typed: &str) -> Result<String, NameError> {
    let name = typed.trim();
    if name.is_empty() {
        Err(NameError::Empty)
    } else if name.starts_with('.') {
        Err(NameError::Hidden)
    } else if name.contains('/') {
        Err(NameError::Slash)
    } else {
        Ok(name.to_owned())
    }
}

/// The name of a note's file, from the note's name as the user typed it, with
/// the extension or without.
///
/// # Errors
///
/// When it cannot be used.
pub fn note_file(typed: &str) -> Result<String, NameError> {
    let typed = typed.trim();
    let name = folder_name(note_name(typed).unwrap_or(typed))?;
    Ok(format!("{name}.{EXTENSION}"))
}

/// The name of the note kept in `file`, or none when it is not a note's.
#[must_use]
pub fn note_name(file: &str) -> Option<&str> {
    let (name, extension) = file.rsplit_once('.')?;
    extension.eq_ignore_ascii_case(EXTENSION).then_some(name)
}

/// Whether a file or folder called `name` shows in the manager. What is hidden
/// does not, nor what has a name that is not text, which could not be asked
/// for again.
#[must_use]
pub fn shows(name: &str) -> bool {
    !name.starts_with('.') && !name.contains(char::REPLACEMENT_CHARACTER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_number_free() {
        let free = |taken: &[&str]| first_free("Untitled", |name| taken.contains(&name));
        assert_eq!(free(&[]), "Untitled");
        assert_eq!(free(&["Untitled"]), "Untitled 2");
        assert_eq!(free(&["Untitled", "Untitled 2"]), "Untitled 3");
        assert_eq!(free(&["Untitled", "Untitled 3"]), "Untitled 2");
        assert_eq!(free(&["Untitled 2"]), "Untitled");
    }

    #[test]
    fn names_as_they_are_typed() {
        assert_eq!(folder_name(" A b ").as_deref(), Ok("A b"));
        assert_eq!(folder_name("v1.0").as_deref(), Ok("v1.0"));
        assert_eq!(note_file(" Ação 👩‍👧 ").as_deref(), Ok("Ação 👩‍👧.md"));
        assert_eq!(note_file("a.md").as_deref(), Ok("a.md"));
        assert_eq!(note_file("a.MD ").as_deref(), Ok("a.md"));
        assert_eq!(note_file("v1.0").as_deref(), Ok("v1.0.md"));
    }

    #[test]
    fn names_that_cannot_be_used() {
        for (typed, error) in [
            ("", NameError::Empty),
            ("  ", NameError::Empty),
            (".md", NameError::Empty),
            (".git", NameError::Hidden),
            ("..", NameError::Hidden),
            ("a/b", NameError::Slash),
        ] {
            assert_eq!(note_file(typed), Err(error), "{typed}");
        }
        assert_eq!(folder_name("../a"), Err(NameError::Hidden));
        assert_eq!(folder_name("/a"), Err(NameError::Slash));
    }

    #[test]
    fn a_note_is_an_md_file() {
        assert_eq!(note_name("a b.md"), Some("a b"));
        assert_eq!(note_name("a.b.MD"), Some("a.b"));
        assert_eq!(note_name("a.txt"), None);
        assert_eq!(note_name("md"), None);
    }

    #[test]
    fn what_is_hidden_does_not_show() {
        assert!(shows("a.b"));
        assert!(!shows(".git"));
        assert!(!shows("a\u{fffd}.md"));
    }
}
