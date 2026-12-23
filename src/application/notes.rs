//! Reading a note and writing it back with nothing lost (FR-12).

use std::io;
use std::path::Path;

use super::ports::NoteStore;
use crate::domain::note_text::{NotUtf8, NoteText};

/// Why a note could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// The file could not be read.
    Unreadable(io::Error),
    /// The file is not UTF-8 text: shown as text, some of it would be lost.
    NotText,
}

/// Opens the note at `path`.
///
/// # Errors
///
/// When it cannot be read, or is not UTF-8 text.
pub fn open(store: &impl NoteStore, path: &Path) -> Result<NoteText, OpenError> {
    let bytes = store.read(path).map_err(OpenError::Unreadable)?;
    NoteText::decode(bytes).map_err(|NotUtf8| OpenError::NotText)
}

/// Saves `note` at `path`.
///
/// # Errors
///
/// When it cannot be written; the file is then as it was.
pub fn save(store: &impl NoteStore, path: &Path, note: &NoteText) -> io::Result<()> {
    store.write(path, &note.encode())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// One file in memory; `None` fails to read and to write.
    struct Memory(RefCell<Option<Vec<u8>>>);

    impl NoteStore for Memory {
        fn read(&self, _: &Path) -> io::Result<Vec<u8>> {
            self.0
                .borrow()
                .clone()
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }

        fn write(&self, _: &Path, bytes: &[u8]) -> io::Result<()> {
            match &mut *self.0.borrow_mut() {
                Some(file) => {
                    bytes.clone_into(file);
                    Ok(())
                }
                None => Err(io::ErrorKind::PermissionDenied.into()),
            }
        }
    }

    fn memory(bytes: &[u8]) -> Memory {
        Memory(RefCell::new(Some(bytes.to_vec())))
    }

    const PATH: &str = "note.md";

    #[test]
    fn an_edited_note_is_saved_with_its_line_endings() {
        let store = memory(b"# a\r\nb\r\n");
        let mut note = open(&store, Path::new(PATH)).unwrap();
        assert_eq!(note.text(), "# a\nb\n");
        note.set_text("# a\nc\nd\n".to_owned());
        save(&store, Path::new(PATH), &note).unwrap();
        assert_eq!(store.0.borrow().as_deref(), Some(&b"# a\r\nc\r\nd\r\n"[..]));
    }

    #[test]
    fn a_file_that_is_not_text_is_not_opened() {
        let error = open(&memory(b"caf\xe9"), Path::new(PATH)).unwrap_err();
        assert!(matches!(error, OpenError::NotText));
    }

    #[test]
    fn failures_come_back() {
        let store = Memory(RefCell::new(None));
        let error = open(&store, Path::new(PATH)).unwrap_err();
        assert!(
            matches!(error, OpenError::Unreadable(error) if error.kind() == io::ErrorKind::NotFound)
        );
        let error = save(&store, Path::new(PATH), &NoteText::default()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }
}
