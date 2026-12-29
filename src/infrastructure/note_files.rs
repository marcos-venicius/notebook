//! Notes as files on the disk (FR-20).

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use gio::glib::{Checksum, ChecksumType, DateTime};
use gio::prelude::FileExt;

use super::atomic_file::write_atomically;
use crate::application::ports::{Listed, NoteStore};

/// The disk, where every note is an ordinary file.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoteFiles;

impl NoteStore for NoteFiles {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        // Anything else, such as a device, might never end.
        if fs::metadata(path)?.is_file() {
            fs::read(path)
        } else {
            Err(ErrorKind::InvalidInput.into())
        }
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        write_atomically(path, bytes)
    }

    fn exists(&self, path: &Path) -> bool {
        // Not `Path::exists`, which says no for a link that leads nowhere. And
        // what cannot be looked at is not taken as gone.
        fs::symlink_metadata(path).err().is_none_or(|error| {
            !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
        })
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
            // What a link that leads nowhere says is no note. Anything else is
            // there, even when it cannot be looked at.
            let folder = match (fs::metadata(entry.path()), entry.file_type()) {
                (Ok(kind), _) => kind.is_dir(),
                (Err(_), Ok(kind)) if !kind.is_symlink() => kind.is_dir(),
                _ => continue,
            };
            listed.push(Listed {
                name: entry.file_name().to_string_lossy().into_owned(),
                folder,
            });
        }
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(listed)
    }

    fn mark(&self, bytes: &[u8]) -> (String, String) {
        let code = digest(ChecksumType::Sha256, bytes)
            .chars()
            .take(8)
            .collect();
        (time_before(0), code)
    }

    fn disk(&self, path: &Path) -> u64 {
        fs::metadata(path).map(|it| it.dev()).unwrap_or_default()
    }

    fn week_ago(&self) -> String {
        time_before(7)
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

/// The MD5 of `bytes`, to tell whether two files are the same, as Drive does.
#[must_use]
pub fn sum(bytes: &[u8]) -> String {
    digest(ChecksumType::Md5, bytes)
}

/// The time in UTC so many `days` ago, as the names of images have it.
fn time_before(days: i32) -> String {
    let then = DateTime::now_utc().and_then(|now| now.add_days(-days));
    let time = then.and_then(|then| then.format("%Y%m%dT%H%M%SZ"));
    time.map(String::from).unwrap_or_default()
}

fn digest(kind: ChecksumType, bytes: &[u8]) -> String {
    let sum = Checksum::new(kind).and_then(|mut sum| {
        sum.update(bytes);
        sum.string()
    });
    sum.unwrap_or_default()
}

/// This computer and today, for the name of a file.
#[must_use]
pub fn computer_and_day() -> String {
    let day = DateTime::now_local().and_then(|now| now.format("%Y-%m-%d"));
    let computer = gio::glib::host_name().replace('/', "-");
    format!("{computer}, {}", day.unwrap_or_default())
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
    fn only_a_file_is_read() -> io::Result<()> {
        let folder = TempPath::new();
        fs::create_dir(&folder.0)?;
        fs::write(folder.0.join("a"), b"b")?;
        assert_eq!(NoteFiles.read(&folder.0.join("a"))?, b"b");
        let refused = NoteFiles.read(Path::new("/dev/null")).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::InvalidInput);
        Ok(())
    }

    #[test]
    fn an_image_is_marked_with_the_time_and_what_it_has() {
        let (time, code) = NoteFiles.mark(b"abc");
        // The start of the SHA-256 of "abc", as its standard has it.
        assert_eq!(code, "ba7816bf");
        assert_ne!(NoteFiles.mark(b"abd").1, code);
        let name = crate::domain::images::image_name(&time, &code, "image/png");
        assert_eq!(crate::domain::images::code_of(&name), Some(code.as_str()));
        let year = &time[..4];
        assert!(("2026".."2200").contains(&year), "{time}");
    }

    #[test]
    fn a_week_ago_is_seven_days_before_now() {
        let read = |time: &str| {
            let zone = gio::glib::TimeZone::utc();
            DateTime::from_iso8601(time, Some(&zone)).unwrap()
        };
        let before = NoteFiles.week_ago();
        let now = read(&NoteFiles.mark(b"").0);
        let passed = now.difference(&read(&before)).as_seconds();
        let week = 7 * 24 * 60 * 60;
        assert!((week..week + 60).contains(&passed), "{before}");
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
    fn what_cannot_be_looked_at_is_still_there() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let folder = TempPath::new();
        let shut = folder.0.join("shut");
        fs::create_dir_all(shut.join("inside"))?;
        fs::write(shut.join("a.md"), b"a")?;
        std::os::unix::fs::symlink("a.md", shut.join("link.md"))?;
        // It says what it has, and nothing more of it.
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o600))?;
        let listed = NoteFiles.list(&shut);
        let is_there = NoteFiles.exists(&shut.join("a.md"));
        let read = NoteFiles.read(&shut.join("a.md"));
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o700))?;
        let listed = listed?.into_iter().map(|it| (it.name, it.folder));
        let expected = [("a.md".to_owned(), false), ("inside".to_owned(), true)];
        assert_eq!(listed.collect::<Vec<_>>(), expected);
        assert!(is_there);
        assert_eq!(read.unwrap_err().kind(), ErrorKind::PermissionDenied);
        // A file has nothing in it.
        assert!(!NoteFiles.exists(&shut.join("a.md/b.md")));
        Ok(())
    }

    #[test]
    fn what_is_on_one_disk_says_the_same() {
        let disk = |path: &str| NoteFiles.disk(Path::new(path));
        assert_eq!(disk("/proc"), disk("/proc/self"));
        assert_ne!(disk("/proc"), disk("/"));
        assert_eq!(disk("/none"), 0);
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

    #[test]
    fn the_code_of_a_file_is_the_one_of_drive() {
        let expected = "900150983cd24fb0d6963f7d28e17f72";
        assert_eq!(sum(b"abc"), expected);
    }

    #[test]
    fn a_copy_says_the_computer_and_the_day() {
        let text = computer_and_day();
        let (computer, day) = text.rsplit_once(", ").unwrap();
        assert!(!computer.is_empty() && !computer.contains('/'));
        let parts: Vec<usize> = day.split('-').map(str::len).collect();
        assert_eq!(parts, [4, 2, 2]);
    }
}
