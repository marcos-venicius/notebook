//! What the use cases need from outside, implemented by the infrastructure.

use std::io;
use std::path::Path;

/// Where notes are kept.
pub trait NoteStore {
    /// The bytes of the note at `path`.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// Puts `bytes` in place of the note at `path`, all or nothing (FR-33).
    ///
    /// # Errors
    ///
    /// When it cannot be written; the note is then as it was.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Whether there is anything at `path`: a note, a folder or a link.
    fn exists(&self, path: &Path) -> bool;
}
