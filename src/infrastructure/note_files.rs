//! Notes as files on the disk (FR-20).

use std::path::{Path, PathBuf};
use std::{fs, io};

use gio::prelude::FileExt;

use super::atomic_file::write_atomically;
use crate::application::ports::{Listed, NoteStore};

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

    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn real(&self, path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
    }

    fn list(&self, path: &Path) -> io::Result<Vec<Listed>> {
        let mut listed = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            // What a link that leads nowhere says is no note.
            if let Ok(kind) = fs::metadata(entry.path()) {
                listed.push(Listed {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    folder: kind.is_dir(),
                });
            }
        }
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(listed)
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        gio::File::for_path(path)
            .trash(gio::Cancellable::NONE)
            .map_err(|error| io::Error::other(error.message().to_owned()))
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

    #[test]
    fn a_folder_is_listed_by_name() -> io::Result<()> {
        let folder = TempPath::new();
        NoteFiles.create_folder(&folder.0.join("b/inside"))?;
        for name in ["c.md", "a.txt"] {
            fs::write(folder.0.join(name), b"")?;
        }
        std::os::unix::fs::symlink("b", folder.0.join("d"))?;
        std::os::unix::fs::symlink("nowhere", folder.0.join("e.md"))?;
        let found: Vec<_> = NoteFiles
            .list(&folder.0)?
            .into_iter()
            .map(|listed| (listed.name, listed.folder))
            .collect();
        let named = |name: &str, folder| (name.to_owned(), folder);
        assert_eq!(
            found,
            [
                named("a.txt", false),
                named("b", true),
                named("c.md", false),
                named("d", true)
            ]
        );
        NoteFiles.list(&folder.0.join("none")).unwrap_err();
        Ok(())
    }

    #[test]
    fn links_are_followed_to_where_they_lead() -> io::Result<()> {
        let folder = TempPath::new();
        fs::create_dir(&folder.0)?;
        let root = fs::canonicalize(&folder.0)?;
        let (file, link) = (root.join("a.md"), root.join("b.md"));
        fs::write(&file, b"")?;
        std::os::unix::fs::symlink("a.md", &link)?;
        assert_eq!(NoteFiles.real(&link), file);
        let gone = root.join("gone.md");
        assert_eq!(NoteFiles.real(&gone), gone);
        assert!(NoteFiles.is_folder(&root));
        assert!(!NoteFiles.is_folder(&file));
        Ok(())
    }

    #[test]
    fn a_folder_moves_with_what_is_in_it() -> io::Result<()> {
        let folder = TempPath::new();
        let (from, to) = (folder.0.join("a"), folder.0.join("b"));
        fs::create_dir_all(&from)?;
        fs::write(from.join("n.md"), b"n")?;
        NoteFiles.rename(&from, &to)?;
        assert_eq!(fs::read(to.join("n.md"))?, b"n");
        assert!(!from.exists());
        Ok(())
    }
}
