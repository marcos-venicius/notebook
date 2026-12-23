//! Notes as files on the disk (FR-20).

use std::path::Path;
use std::{fs, io};

use super::atomic_file::write_atomically;
use crate::application::ports::NoteStore;

/// The disk, where every note is an ordinary file.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoteFiles;

impl NoteStore for NoteFiles {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        write_atomically(path, bytes)
    }
}
