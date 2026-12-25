//! An export as a zip file (FR-75): `notebook.toml`, with the settings, and
//! the notes folder under `notes/`.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::atomic_file::fill_atomically;
use crate::application::ports::{Archive, ArchiveError, Packed};
use crate::application::transfer::Profile;

/// The file with the settings.
const SETTINGS: &str = "notebook.toml";

/// The folder with the notes.
const NOTES: &str = "notes/";

/// The version of all this. It goes up when a version of Notebook that does
/// not know the change would import wrongly.
const VERSION: u32 = 1;

/// What [`SETTINGS`] holds.
#[derive(Serialize, Deserialize)]
struct Settings {
    version: u32,
    #[serde(flatten)]
    profile: Profile,
}

/// What is read of [`SETTINGS`] first, whatever else it holds.
#[derive(Deserialize)]
struct Format {
    version: u32,
}

/// Zip files on the disk.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZipFiles;

impl Archive for ZipFiles {
    fn pack(
        &self,
        to: &Path,
        profile: &Profile,
        items: &mut dyn Iterator<Item = io::Result<Packed>>,
    ) -> io::Result<()> {
        // Any file may then be over 4 GiB, for a few bytes more in each.
        let options = SimpleFileOptions::default().large_file(true);
        let settings = toml::to_string(&Settings {
            version: VERSION,
            profile: profile.clone(),
        })
        .map_err(io::Error::other)?;
        fill_atomically(to, |file| {
            let mut zip = ZipWriter::new(file);
            zip.start_file(SETTINGS, options)?;
            zip.write_all(settings.as_bytes())?;
            for item in items {
                let Packed { path, bytes } = item?;
                let name = format!("{NOTES}{path}");
                match bytes {
                    Some(bytes) => {
                        zip.start_file(name, options)?;
                        zip.write_all(&bytes)?;
                    }
                    None => zip.add_directory(name, options)?,
                }
            }
            zip.finish()?;
            Ok(())
        })
    }

    fn profile(&self, from: &Path) -> Result<Profile, ArchiveError> {
        let mut zip = open(from)?;
        let mut text = Vec::new();
        let mut file = zip.by_name(SETTINGS).map_err(refused)?;
        file.read_to_end(&mut text)?;
        let text = String::from_utf8(text).map_err(|_| ArchiveError::Foreign)?;
        let Format { version } = toml::from_str(&text).map_err(|_| ArchiveError::Foreign)?;
        if version > VERSION {
            return Err(ArchiveError::Newer);
        }
        let settings: Settings = toml::from_str(&text).map_err(|_| ArchiveError::Foreign)?;
        Ok(settings.profile)
    }

    fn unpack(
        &self,
        from: &Path,
        each: &mut dyn FnMut(Packed) -> io::Result<()>,
    ) -> Result<(), ArchiveError> {
        let mut zip = open(from)?;
        for index in 0..zip.len() {
            let mut file = zip.by_index(index).map_err(refused)?;
            let name = file.name().map_err(refused)?.into_owned();
            // The folder itself, which other programs may add, is no item.
            let Some(path) = name.strip_prefix(NOTES).filter(|path| !path.is_empty()) else {
                continue;
            };
            let item = if let Some(folder) = path.strip_suffix('/') {
                Packed {
                    path: folder.to_owned(),
                    bytes: None,
                }
            } else {
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes)?;
                Packed {
                    path: path.to_owned(),
                    bytes: Some(bytes),
                }
            };
            each(item)?;
        }
        Ok(())
    }
}

fn open(path: &Path) -> Result<ZipArchive<File>, ArchiveError> {
    ZipArchive::new(File::open(path)?).map_err(refused)
}

fn refused(error: ZipError) -> ArchiveError {
    match error {
        ZipError::Io(error) => ArchiveError::Failed(error),
        _ => ArchiveError::Foreign,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::application::settings::{Language, Theme};
    use crate::infrastructure::test_support::TempPath;

    fn item(path: &str, bytes: Option<&[u8]>) -> Packed {
        Packed {
            path: path.to_owned(),
            bytes: bytes.map(<[u8]>::to_vec),
        }
    }

    fn unpacked(path: &Path) -> Result<Vec<Packed>, ArchiveError> {
        let mut items = Vec::new();
        ZipFiles.unpack(path, &mut |item| {
            items.push(item);
            Ok(())
        })?;
        Ok(items)
    }

    /// A zip as another program makes it, with these files.
    fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    fn is_foreign<T>(read: &Result<T, ArchiveError>) -> bool {
        matches!(read, Err(ArchiveError::Foreign))
    }

    #[test]
    fn what_goes_in_comes_out() {
        let path = TempPath::new();
        let profile = Profile {
            language: Some(Language::PtBr),
            theme: Theme::SerenoDark,
            helix: true,
            wide: true,
            locked: ["a/Ação 👩‍👧.md".to_owned()].into(),
        };
        let items = [
            item("a", None),
            item("a/Ação 👩‍👧.md", Some("# Olá\r\n".as_bytes())),
            item("a/empty.md", Some(b"")),
            item("b.png", Some(&[0, 255, 13, 10])),
        ];
        let mut given = items.iter().cloned().map(Ok);
        ZipFiles.pack(&path.0, &profile, &mut given).unwrap();
        assert_eq!(ZipFiles.profile(&path.0).unwrap(), profile);
        assert_eq!(unpacked(&path.0).unwrap(), items);
    }

    #[test]
    fn how_it_is_inside() {
        let path = TempPath::new();
        let items = [item("a", None), item("a/b.md", Some(b"b"))];
        let mut given = items.into_iter().map(Ok);
        ZipFiles
            .pack(&path.0, &Profile::default(), &mut given)
            .unwrap();
        let mut zip = ZipArchive::new(File::open(&path.0).unwrap()).unwrap();
        let mut names = Vec::new();
        for index in 0..zip.len() {
            let file = zip.by_index(index).unwrap();
            names.push(file.name().unwrap().into_owned());
        }
        assert_eq!(names, ["notebook.toml", "notes/a/", "notes/a/b.md"]);
        let mut settings = String::new();
        let mut file = zip.by_name("notebook.toml").unwrap();
        file.read_to_string(&mut settings).unwrap();
        assert_eq!(
            settings,
            "version = 1\ntheme = \"system\"\nhelix = false\nwide = false\nlocked = []\n"
        );
    }

    #[test]
    fn a_failure_leaves_the_file_as_it_was() {
        let path = TempPath::new();
        fs::write(&path.0, b"old").unwrap();
        let failure = io::Error::from(io::ErrorKind::PermissionDenied);
        let mut items = [Ok(item("a.md", Some(b"a"))), Err(failure)].into_iter();
        let error = ZipFiles
            .pack(&path.0, &Profile::default(), &mut items)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(&path.0).unwrap(), b"old");
    }

    #[test]
    fn only_the_notes_folder_is_unpacked() {
        let path = TempPath::new();
        let files: [(&str, &[u8]); 4] = [
            ("notes/", b""),
            ("other.md", b"1"),
            ("notes/a.md", b"2"),
            ("more/notes/b.md", b"3"),
        ];
        zip_with(&path.0, &files);
        assert_eq!(unpacked(&path.0).unwrap(), [item("a.md", Some(b"2"))]);
    }

    #[test]
    fn unpacking_stops_at_the_first_error() {
        let path = TempPath::new();
        zip_with(&path.0, &[("notes/a.md", b"1"), ("notes/b.md", b"2")]);
        let mut count = 0;
        let stopped = ZipFiles.unpack(&path.0, &mut |_| {
            count += 1;
            Err(io::ErrorKind::StorageFull.into())
        });
        assert!(matches!(stopped, Err(ArchiveError::Failed(_))));
        assert_eq!(count, 1);
    }

    #[test]
    fn what_is_no_export_is_refused() {
        let path = TempPath::new();
        fs::write(&path.0, b"not a zip").unwrap();
        assert!(is_foreign(&ZipFiles.profile(&path.0)));
        assert!(is_foreign(&unpacked(&path.0)));
        let settings: [&[u8]; 4] = [
            b"",
            b"version = 1\ntheme = 3\n",
            b"theme = \"system\"\n",
            b"\xff",
        ];
        for text in settings {
            zip_with(&path.0, &[("notebook.toml", text)]);
            assert!(is_foreign(&ZipFiles.profile(&path.0)), "{text:?}");
        }
        zip_with(&path.0, &[("a.md", b"")]);
        assert!(is_foreign(&ZipFiles.profile(&path.0)));
    }

    #[test]
    fn a_newer_export_is_told_apart() {
        let path = TempPath::new();
        let of_version = |version: u32| {
            let settings = format!("version = {version}\n");
            zip_with(&path.0, &[("notebook.toml", settings.as_bytes())]);
            ZipFiles.profile(&path.0)
        };
        assert_eq!(of_version(1).unwrap(), Profile::default());
        assert!(matches!(of_version(2), Err(ArchiveError::Newer)));
    }

    #[test]
    fn a_failure_of_the_disk_says_what_it_was() {
        let path = TempPath::new();
        let gone = ZipFiles.profile(&path.0);
        assert!(matches!(gone, Err(ArchiveError::Failed(_))));
        let failure = ZipError::Io(io::ErrorKind::NotFound.into());
        assert!(matches!(refused(failure), ArchiveError::Failed(_)));
    }
}
