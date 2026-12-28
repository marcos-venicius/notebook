//! Taking everything to another machine: the notes folder and the settings to
//! one file, and back (FR-75, FR-76).

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::desk::Desk;
use super::manager::Entry;
use super::ports::{Archive, ArchiveError, NoteStore, Packed};
use super::settings::{Language, Theme};
use crate::domain::images;
use crate::domain::names::{first_free, shows};

/// What an export has besides the notes folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The interface language; the system's when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// The color theme.
    pub theme: Theme,
    /// Whether notes have the keys of Helix.
    pub helix: bool,
    /// Whether notes take the whole width of the window.
    pub wide: bool,
    /// The notes that are locked, by their paths from the notes folder.
    pub locked: BTreeSet<String>,
}

/// What to do with a file of an export when the notes folder has another in
/// its place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// It takes the place of the one here, which goes to the trash.
    Replace,
    /// It gets another name. What loses nothing is what is done unless the
    /// user says otherwise.
    #[default]
    Both,
    /// It does not come in.
    Current,
}

/// How a file of an export stands against the notes folder.
enum Stand {
    /// Nothing is in its place.
    Free,
    /// The same is there already.
    Same,
    /// Something else is there.
    Differs,
}

/// The profile of the export `from`, once all of it is known to be fit to
/// come in.
///
/// # Errors
///
/// When it cannot be read, or is no export this version knows. One with a
/// path that no export has, such as one that leaves the notes folder, is not.
pub fn inspect(archive: &impl Archive, from: &Path) -> Result<Profile, ArchiveError> {
    let profile = archive.profile(from)?;
    let mut fit = true;
    archive.unpack(from, &mut |Packed { path, .. }| {
        let mut names = path.split('/').peekable();
        // The only hidden folder an export has (FR-84).
        names.next_if_eq(&images::FOLDER);
        fit &= names.all(|name| !name.is_empty() && shows(name));
        Ok(())
    })?;
    if fit {
        Ok(profile)
    } else {
        Err(ArchiveError::Foreign)
    }
}

impl<S: NoteStore> Desk<S> {
    /// Writes the notes folder and `profile`, with the notes locked in it, to
    /// the file `to`.
    ///
    /// # Errors
    ///
    /// When something cannot be read or written; what was at `to` is then as
    /// it was.
    pub fn export(
        &self,
        archive: &impl Archive,
        to: &Path,
        mut profile: Profile,
    ) -> io::Result<()> {
        self.store.list(&self.folder)?;
        let mut entries = Vec::new();
        self.walk("", |_| true, &mut Vec::new(), &mut entries);
        if self.store.is_folder(&self.folder.join(images::FOLDER)) {
            entries.push(Entry {
                path: images::FOLDER.to_owned(),
                folder: true,
                others: false,
            });
            self.walk(images::FOLDER, |_| true, &mut Vec::new(), &mut entries);
        }
        let real = self.store.real(to);
        entries.retain(|entry| self.store.real(&self.folder.join(&entry.path)) != real);
        profile.locked = entries
            .iter()
            .filter(|entry| self.locked.contains(&self.folder.join(&entry.path)))
            .map(|entry| entry.path.clone())
            .collect();
        let mut items = entries.into_iter().map(|entry| {
            let place = self.folder.join(&entry.path);
            let bytes = if entry.folder {
                // One that cannot be read would go as if it were empty.
                self.store.list(&place)?;
                None
            } else {
                Some(self.store.read(&place)?)
            };
            Ok(Packed {
                path: entry.path,
                bytes,
            })
        });
        archive.pack(to, &profile, &mut items)
    }

    /// The files of the export `from` that have something else in their place
    /// here, by their paths in it.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    pub fn conflicts(
        &self,
        archive: &impl Archive,
        from: &Path,
    ) -> Result<Vec<String>, ArchiveError> {
        let mut conflicts = Vec::new();
        archive.unpack(from, &mut |Packed { path, bytes }| {
            if let Some(bytes) = bytes
                && let (_, Stand::Differs) = self.stand(&path, &bytes)
            {
                conflicts.push(path);
            }
            Ok(())
        })?;
        Ok(conflicts)
    }

    /// Brings in what the export `from` has, doing as `choices` say with each
    /// of its [`Desk::conflicts`], and locks the notes that are `locked` in
    /// it. Gives how many files came in.
    ///
    /// # Errors
    ///
    /// When something cannot be read or written. What came in before stays.
    pub fn import(
        &mut self,
        archive: &impl Archive,
        from: &Path,
        locked: &BTreeSet<String>,
        choices: &HashMap<String, Keep>,
    ) -> Result<usize, ArchiveError> {
        let mut count = 0;
        archive.unpack(from, &mut |Packed { path, bytes }| {
            let Some(bytes) = bytes else {
                return self.store.create_folder(&self.landing(&path));
            };
            let (mut place, stand) = self.stand(&path, &bytes);
            if let Stand::Differs = stand {
                match choices.get(&path).copied().unwrap_or_default() {
                    Keep::Current => return Ok(()),
                    Keep::Both => place = self.beside(&place),
                    Keep::Replace => {
                        self.store.trash(&place)?;
                        // Its lock goes with it.
                        self.locked.remove(&place);
                    }
                }
            }
            if !matches!(stand, Stand::Same) {
                self.store.write(&place, &bytes)?;
                count += 1;
            }
            if locked.contains(&path) {
                self.set_locked(place, true);
            }
            Ok(())
        })?;
        Ok(count)
    }

    /// Where the file at `path` in an export goes, and what is there.
    fn stand(&self, path: &str, bytes: &[u8]) -> (PathBuf, Stand) {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let place = self.landing(folder).join(name);
        if !self.store.exists(&place) {
            (place, Stand::Free)
        } else if self.store.is_folder(&place) {
            // Folders are never replaced.
            (self.beside(&place), Stand::Free)
        } else if self.store.read(&place).is_ok_and(|here| here == bytes) {
            (place, Stand::Same)
        } else {
            (place, Stand::Differs)
        }
    }

    /// Where the folder at `path` in an export goes: into the one of the same
    /// name, or beside a file that has its name.
    fn landing(&self, path: &str) -> PathBuf {
        let names = path.split('/').filter(|name| !name.is_empty());
        names.fold(self.folder.clone(), |above, name| {
            let is_file = |name: &str| {
                let place = above.join(name);
                self.store.exists(&place) && !self.store.is_folder(&place)
            };
            above.join(first_free(name, is_file))
        })
    }

    /// The first place free for another file with the name of the one at
    /// `place`: "Ideas 2.md" for "Ideas.md".
    fn beside(&self, place: &Path) -> PathBuf {
        let part = |part: Option<&std::ffi::OsStr>| {
            part.unwrap_or_default().to_string_lossy().into_owned()
        };
        let extension = match place.extension() {
            Some(extension) => format!(".{}", part(Some(extension))),
            None => String::new(),
        };
        let file = |name: &str| place.with_file_name(format!("{name}{extension}"));
        file(&first_free(&part(place.file_stem()), |name| {
            self.is_taken(&file(name))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::test_support::{Memory, Parcel, Parcels};

    const ZIP: &str = "/a.zip";

    fn desk<'a>(store: &'a Memory, files: &[(&str, &str)]) -> Desk<&'a Memory> {
        store.create_folder_at("/n");
        for (path, text) in files {
            store.put(&format!("/n/{path}"), text.as_bytes());
        }
        Desk::new(store, "/n".into(), "Untitled".to_owned())
    }

    fn text(store: &Memory, path: &str) -> Option<String> {
        let bytes = store.get(&format!("/n/{path}"))?;
        Some(String::from_utf8(bytes).unwrap())
    }

    /// What exporting to `to` writes: its profile, and each path with what it
    /// holds, folders with a `/`.
    fn exported(desk: &Desk<&Memory>, to: &str) -> (Profile, Vec<String>) {
        let parcels = Parcels::default();
        let profile = Profile {
            wide: true,
            ..Profile::default()
        };
        desk.export(&&parcels, Path::new(to), profile).unwrap();
        let Parcel { profile, items } = parcels.kept.borrow()[Path::new(to)].clone();
        let shown = items.into_iter().map(|(path, bytes)| match bytes {
            Some(bytes) => format!("{path}={}", String::from_utf8(bytes).unwrap()),
            None => format!("{path}/"),
        });
        (profile, shown.collect())
    }

    /// Imports `parcel`, with the notes `locked` in it, as `choices` say.
    fn import(
        desk: &mut Desk<&Memory>,
        parcel: Parcel,
        locked: &[&str],
        choices: &[(&str, Keep)],
    ) -> usize {
        let parcels = Parcels::with(ZIP, parcel);
        let locked = locked.iter().map(|&path| path.to_owned()).collect();
        let choices = choices.iter().map(|&(path, keep)| (path.to_owned(), keep));
        desk.import(&&parcels, Path::new(ZIP), &locked, &choices.collect())
            .unwrap()
    }

    fn conflicts(desk: &Desk<&Memory>, files: &[(&str, &str)]) -> Vec<String> {
        let parcels = Parcels::with(ZIP, Parcel::of(files));
        desk.conflicts(&&parcels, Path::new(ZIP)).unwrap()
    }

    #[test]
    fn everything_that_is_not_hidden_is_exported() {
        let store = Memory::default();
        let files = [
            ("a.md", "1"),
            ("b/c.md", "2"),
            ("b/d.png", "3"),
            (".git/e", "4"),
            ("b/.f.md", "5"),
        ];
        let desk = desk(&store, &files);
        store.create_folder_at("/n/g");
        let (profile, items) = exported(&desk, ZIP);
        assert_eq!(items, ["a.md=1", "b/", "b/c.md=2", "b/d.png=3", "g/"]);
        assert!(profile.wide);
    }

    #[test]
    fn the_images_go_with_the_notes() {
        let store = Memory::default();
        let files = [("a.md", "1"), (".images/b.png", "2"), (".images/.c", "3")];
        let desk = desk(&store, &files);
        let items = exported(&desk, ZIP).1;
        assert_eq!(items, ["a.md=1", ".images/", ".images/b.png=2"]);
    }

    #[test]
    fn an_export_does_not_have_itself() {
        let store = Memory::default();
        let desk = desk(&store, &[("a.md", "1"), ("a.zip", "old"), ("b.zip", "2")]);
        assert_eq!(exported(&desk, "/n/a.zip").1, ["a.md=1", "b.zip=2"]);
    }

    #[test]
    fn an_export_has_the_locks_of_its_notes() {
        let store = Memory::default();
        let mut desk = desk(&store, &[("a.md", "1"), ("b/c.md", "2")]);
        for path in ["/n/b/c.md", "/n/gone.md", "/elsewhere/a.md"] {
            desk.set_locked(path.into(), true);
        }
        let locked = exported(&desk, ZIP).0.locked;
        assert_eq!(locked, BTreeSet::from(["b/c.md".to_owned()]));
    }

    #[test]
    fn what_cannot_be_read_stops_the_export() {
        let store = Memory::default();
        let desk = desk(&store, &[("a.md", "1")]);
        store.refuse(true);
        let parcels = Parcels::default();
        let to = Path::new(ZIP);
        desk.export(&&parcels, to, Profile::default()).unwrap_err();
        assert_eq!(parcels.kept.borrow().len(), 0);
    }

    #[test]
    fn only_an_export_with_fit_paths_is_known() {
        let inspected = |path: &str| {
            let mut parcel = Parcel::of(&[("a.md", ""), (path, ""), ("z.md", "")]);
            parcel.profile.helix = true;
            inspect(&&Parcels::with(ZIP, parcel), Path::new(ZIP))
        };
        for path in ["b.md", "b/c d.png", "b/", ".images/", ".images/a.png"] {
            assert!(inspected(path).unwrap().helix, "{path}");
        }
        for path in [
            "../b.md",
            "b/../../c",
            "/etc/b",
            "b//c",
            ".git/hooks/",
            ".images/.a.png",
            "b/.images/a.png",
            ".images2/a.png",
            "./b",
        ] {
            let refused = inspected(path);
            assert!(matches!(refused, Err(ArchiveError::Foreign)), "{path}");
        }
        let nothing = inspect(&&Parcels::default(), Path::new(ZIP));
        assert!(matches!(nothing, Err(ArchiveError::Foreign)));
    }

    #[test]
    fn files_and_folders_come_in() {
        let store = Memory::default();
        let mut desk = desk(&store, &[("a.md", "1"), ("b/mine.md", "2")]);
        let files = [("a.md", "1"), ("b/", ""), ("b/c/d.md", "3"), ("e/", "")];
        assert_eq!(conflicts(&desk, &files), [""; 0]);
        assert_eq!(import(&mut desk, Parcel::of(&files), &[], &[]), 1);
        assert_eq!(text(&store, "b/c/d.md").as_deref(), Some("3"));
        assert_eq!(text(&store, "b/mine.md").as_deref(), Some("2"));
        assert!((&store).is_folder(Path::new("/n/e")));
        assert_eq!(store.trashed(), [""; 0]);
    }

    #[test]
    fn each_file_that_differs_has_its_own_answer() {
        let store = Memory::default();
        let here = ["a.md", "b/c.md", "d.tar.gz", "e", "f.md"].map(|path| (path, "here"));
        let mut desk = desk(&store, &here);
        store.put("/n/b/c 2.md", b"taken");
        let there = here.map(|(path, _)| (path, "there"));
        assert_eq!(conflicts(&desk, &there), here.map(|(path, _)| path));
        let choices = [
            ("a.md", Keep::Replace),
            ("b/c.md", Keep::Both),
            ("d.tar.gz", Keep::Both),
            ("e", Keep::Both),
            ("f.md", Keep::Current),
        ];
        assert_eq!(import(&mut desk, Parcel::of(&there), &[], &choices), 4);
        assert_eq!(store.trashed(), ["/n/a.md"]);
        for (path, held) in [
            ("a.md", "there"),
            ("b/c.md", "here"),
            ("b/c 2.md", "taken"),
            ("b/c 3.md", "there"),
            ("d.tar 2.gz", "there"),
            ("e", "here"),
            ("e 2", "there"),
            ("f.md", "here"),
        ] {
            assert_eq!(text(&store, path).as_deref(), Some(held), "{path}");
        }
        assert_eq!(text(&store, "f 2.md"), None);
    }

    #[test]
    fn with_no_answer_both_stay() {
        let store = Memory::default();
        let mut desk = desk(&store, &[("a.md", "here")]);
        import(&mut desk, Parcel::of(&[("a.md", "there")]), &[], &[]);
        assert_eq!(text(&store, "a.md").as_deref(), Some("here"));
        assert_eq!(text(&store, "a 2.md").as_deref(), Some("there"));
    }

    #[test]
    fn a_folder_and_a_file_of_one_name_both_stay() {
        let store = Memory::default();
        let mut desk = desk(&store, &[("a", "file"), ("b.md/c.md", "inside")]);
        let files = [("a/", ""), ("a/d.md", "1"), ("a/e.md", "2"), ("b.md", "3")];
        assert_eq!(conflicts(&desk, &files), [""; 0]);
        assert_eq!(import(&mut desk, Parcel::of(&files), &[], &[]), 3);
        for (path, held) in [
            ("a", "file"),
            ("a 2/d.md", "1"),
            ("a 2/e.md", "2"),
            ("b 2.md", "3"),
            ("b.md/c.md", "inside"),
        ] {
            assert_eq!(text(&store, path).as_deref(), Some(held), "{path}");
        }
        assert_eq!(store.trashed(), [""; 0]);
    }

    #[test]
    fn locks_come_with_their_notes() {
        let store = Memory::default();
        let names = ["both.md", "current.md", "open.md", "replace.md", "same.md"];
        let mut desk = desk(&store, &names.map(|path| (path, "here")));
        for path in ["/n/open.md", "/n/replace.md"] {
            desk.set_locked(path.into(), true);
        }
        let files = [
            ("both.md", "there"),
            ("current.md", "there"),
            ("new.md", "there"),
            ("open.md", "here"),
            ("replace.md", "there"),
            ("same.md", "here"),
        ];
        let choices = [("current.md", Keep::Current), ("replace.md", Keep::Replace)];
        let locked = ["both.md", "current.md", "same.md", "new.md"];
        import(&mut desk, Parcel::of(&files), &locked, &choices);
        let locks = ["both 2.md", "new.md", "open.md", "same.md"];
        let locks = locks.map(|path| Path::new("/n").join(path));
        assert_eq!(*desk.locked(), BTreeSet::from(locks));
    }

    #[test]
    fn what_came_in_before_a_failure_stays() {
        let store = Memory::default();
        let mut desk = desk(&store, &[]);
        let parcels = Parcels::with(ZIP, Parcel::of(&[("a.md", "1"), ("b.md", "2")]));
        parcels.cut.set(Some(1));
        let from = Path::new(ZIP);
        let came = desk.import(&&parcels, from, &BTreeSet::new(), &HashMap::new());
        assert!(matches!(came, Err(ArchiveError::Failed(_))));
        assert_eq!(text(&store, "a.md").as_deref(), Some("1"));
        assert_eq!(text(&store, "b.md"), None);
        desk.conflicts(&&parcels, from).unwrap_err();
        inspect(&&parcels, from).unwrap_err();
    }
}
