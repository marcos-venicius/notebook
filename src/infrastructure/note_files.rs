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

    fn exists(&self, path: &Path) -> bool {
        // Not `Path::exists`, which says no for a link that leads nowhere.
        fs::symlink_metadata(path).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::test_support::TempPath;

    #[test]
    fn anything_at_the_path_exists() -> io::Result<()> {
        let folder = TempPath::new();
        fs::create_dir_all(folder.0.join("folder"))?;
        fs::write(folder.0.join("note.md"), b"")?;
        std::os::unix::fs::symlink("nowhere", folder.0.join("link"))?;
        for name in ["folder", "note.md", "link"] {
            assert!(NoteFiles.exists(&folder.0.join(name)), "{name}");
        }
        assert!(!NoteFiles.exists(&folder.0.join("nothing")));
        Ok(())
    }
}
