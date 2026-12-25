//! Writing a file so that it is never seen half written (FR-33).

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Replaces `path` with `bytes`: they go to a temporary file in the same
/// folder, with the permissions the file at `path` has, which is then renamed
/// over it. A crash leaves either the old file or the new one, never a mix.
/// Creates the folder when needed. A link is followed: the file it leads to
/// is the one replaced, and the link stays.
///
/// # Errors
///
/// When the folder cannot be created or the file cannot be written or
/// renamed. The temporary file is removed on failure.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fill_atomically(path, |file| file.write_all(bytes))
}

/// As [`write_atomically`], with what `write` writes.
///
/// # Errors
///
/// As [`write_atomically`], and when `write` fails; the file at `path` is then
/// as it was.
pub fn fill_atomically(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let folder = folder_of(&target);
    fs::create_dir_all(folder)?;
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = Temporary(folder.join(name));
    let mut file = File::create(&temporary.0)?;
    if let Ok(existing) = fs::metadata(&target) {
        fs::set_permissions(&temporary.0, existing.permissions())?;
    }
    write(&mut file)?;
    file.sync_all()?;
    fs::rename(&temporary.0, &target)?;
    // The rename itself is safe on the disk once the folder is; a folder
    // that cannot be synced still holds the new file.
    if let Ok(folder) = File::open(folder) {
        folder.sync_all().ok();
    }
    Ok(())
}

/// The temporary file, gone when this is dropped; once it was put in place,
/// there is nothing left at its path.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

/// The folder `path` is in; the current one for a bare file name.
fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::test_support::TempPath;

    #[test]
    fn writes_into_a_new_folder() -> io::Result<()> {
        let folder = TempPath::new();
        let path = folder.0.join("a").join("b.md");
        write_atomically(&path, b"one")?;
        assert_eq!(fs::read(&path)?, b"one");
        Ok(())
    }

    #[test]
    fn replaces_an_existing_file_and_leaves_nothing_behind() -> io::Result<()> {
        let folder = TempPath::new();
        let path = folder.0.join("note.md");
        write_atomically(&path, b"old")?;
        write_atomically(&path, b"new")?;
        assert_eq!(fs::read(&path)?, b"new");
        let names: Vec<_> = fs::read_dir(&folder.0)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<_>>()?;
        assert_eq!(names, ["note.md"]);
        Ok(())
    }

    #[test]
    fn a_failed_rename_removes_the_temporary_file() -> io::Result<()> {
        let folder = TempPath::new();
        // A non-empty folder where the file should go: the rename fails.
        let path = folder.0.join("taken");
        fs::create_dir_all(path.join("inside"))?;
        assert!(write_atomically(&path, b"data").is_err());
        let names: Vec<_> = fs::read_dir(&folder.0)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<_>>()?;
        assert_eq!(names, ["taken"]);
        Ok(())
    }

    #[test]
    fn keeps_the_permissions_of_the_file_it_replaces() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let folder = TempPath::new();
        let path = folder.0.join("note.md");
        fs::create_dir_all(&folder.0)?;
        fs::write(&path, b"old")?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640))?;
        write_atomically(&path, b"new")?;
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o640);
        Ok(())
    }

    #[test]
    fn a_link_stays_and_the_file_it_leads_to_is_replaced() -> io::Result<()> {
        let folder = TempPath::new();
        let (real, link) = (folder.0.join("real.md"), folder.0.join("link.md"));
        fs::create_dir_all(&folder.0)?;
        fs::write(&real, b"old")?;
        std::os::unix::fs::symlink(&real, &link)?;
        write_atomically(&link, b"new")?;
        assert_eq!(fs::read(&real)?, b"new");
        assert!(fs::symlink_metadata(&link)?.is_symlink());
        Ok(())
    }

    #[test]
    fn the_folder_of_a_path() {
        assert_eq!(folder_of(Path::new("/a/b.md")), Path::new("/a"));
        assert_eq!(folder_of(Path::new("b.md")), Path::new("."));
    }
}
