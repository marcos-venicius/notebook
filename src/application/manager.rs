//! The note manager: what is in the notes folder, and creating, renaming,
//! moving and deleting it, with the open notes following along (FR-22 to
//! FR-24, FR-50 to FR-52).

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use super::desk::Desk;
use super::notes::{OpenNote, rewritten};
use super::ports::NoteStore;
use crate::domain::names::{NameError, folder_name, note_file, note_name, shows};
use crate::domain::places::{moved, relative, within};
use crate::domain::tabs::{Tab, Which};

/// A note or a folder in the notes folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path from the notes folder, with the extension.
    pub path: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// Whether it is a folder that holds something the manager does not show,
    /// not counting the folders in it.
    pub others: bool,
}

/// Why something was not done to a note or a folder.
#[derive(Debug)]
pub enum Refusal {
    /// The name cannot be used.
    Name(NameError),
    /// Something has that name there already.
    Taken {
        /// The name.
        name: String,
        /// Whether either is a folder, which is never replaced (FR-52).
        folder: bool,
    },
    /// The disk refused it.
    Failed(io::Error),
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

/// What was renamed or moved.
#[derive(Debug, PartialEq, Eq)]
pub struct Moved {
    /// Where it is now, from the notes folder.
    pub path: String,
    /// The tabs whose note was replaced, and is now nowhere on disk.
    pub orphans: Vec<u64>,
}

impl<S: NoteStore> Desk<S> {
    /// Every note and folder, each folder before what is in it.
    #[must_use]
    pub fn tree(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        let is_note = |name: &str| note_name(name).is_some();
        self.walk("", is_note, &mut Vec::new(), &mut entries);
        entries
    }

    /// Lists the folder at `path`, inside the folders `above`, with the files
    /// whose name `is_wanted`, and says whether it holds something else. What
    /// is hidden is never wanted.
    pub(super) fn walk(
        &self,
        path: &str,
        is_wanted: fn(&str) -> bool,
        above: &mut Vec<PathBuf>,
        entries: &mut Vec<Entry>,
    ) -> bool {
        let place = self.folder.join(path);
        let real = self.store.real(&place);
        // A link to a folder it is in would go on for ever.
        if above.contains(&real) {
            return true;
        }
        above.push(real);
        let mut others = false;
        for listed in self.store.list(&place).unwrap_or_default() {
            if !shows(&listed.name) || !(listed.folder || is_wanted(&listed.name)) {
                others = true;
                continue;
            }
            let path = if path.is_empty() {
                listed.name
            } else {
                format!("{path}/{}", listed.name)
            };
            let at = entries.len();
            entries.push(Entry {
                path: path.clone(),
                folder: listed.folder,
                others: false,
            });
            if listed.folder {
                entries[at].others = self.walk(&path, is_wanted, above, entries);
            }
        }
        above.pop();
        others
    }

    /// Makes an empty note called `name` in `folder`, and gives its path.
    ///
    /// # Errors
    ///
    /// When the name cannot be used or is taken, or the disk refuses it.
    pub fn create_note(&mut self, folder: &str, name: &str) -> Result<String, Refusal> {
        let place = self.free_place(folder, note_file(name))?;
        self.store.write(&place, b"")?;
        Ok(self.way_to(&place))
    }

    /// Makes a folder called `name` in `folder`, and gives its path.
    ///
    /// # Errors
    ///
    /// As [`Desk::create_note`].
    pub fn create_folder(&mut self, folder: &str, name: &str) -> Result<String, Refusal> {
        let place = self.free_place(folder, folder_name(name))?;
        self.store.create_folder(&place)?;
        Ok(self.way_to(&place))
    }

    /// Gives the note or folder at `path` another name. A note with that name
    /// already there goes to the trash when the user said to `replace` it.
    ///
    /// # Errors
    ///
    /// As [`Desk::create_note`]; nothing is then changed.
    pub fn rename(&mut self, path: &str, name: &str, replace: bool) -> Result<Moved, Refusal> {
        let from = self.item(path)?;
        let file = if self.store.is_folder(&from) {
            folder_name(name)
        } else {
            note_file(name)
        };
        let to = from.with_file_name(file.map_err(Refusal::Name)?);
        self.put(&from, &to, replace)
    }

    /// Moves the note or folder at `path` into `folder`, replacing as
    /// [`Desk::rename`] does.
    ///
    /// # Errors
    ///
    /// As [`Desk::rename`].
    pub fn move_into(&mut self, path: &str, folder: &str, replace: bool) -> Result<Moved, Refusal> {
        let from = self.item(path)?;
        let to = self
            .place(folder)?
            .join(from.file_name().unwrap_or_default());
        self.put(&from, &to, replace)
    }

    /// Sends the note or folder at `path` to the trash. The tabs of its notes
    /// close, but for those with unsaved changes, which are given.
    ///
    /// # Errors
    ///
    /// When the disk refuses it; nothing is then changed.
    pub fn delete(&mut self, path: &str) -> Result<Vec<u64>, Refusal> {
        let place = self.item(path)?;
        self.store.trash(&place)?;
        let pending = self.close_saved(&place);
        // A note still open can be saved there again.
        let open = self.files();
        self.locked
            .retain(|note| !note.starts_with(&place) || open.contains(note));
        for id in &pending {
            if let Some(note) = self.tabs.get_mut(*id) {
                note.look(&self.store);
            }
        }
        Ok(pending)
    }

    /// What is at `to`, or is about to be, is the note at `from` or a copy:
    /// when that one is locked, this one is too. Says whether it changed.
    pub fn carry_lock(&mut self, from: &Path, to: &Path) -> bool {
        let carries = self.locked.contains(from) && !self.locked.contains(to);
        if carries {
            self.set_locked(to.to_owned(), true);
        }
        carries
    }

    /// There is no note at `place` any more: its lock goes, unless it is open
    /// and may be saved there again. Says whether it changed.
    pub fn drop_lock(&mut self, place: &Path) -> bool {
        !self.files().iter().any(|open| open == place) && self.locked.remove(place)
    }

    /// The text of the note at `path`, to be read only.
    #[must_use]
    pub fn peek(&self, path: &str) -> Option<String> {
        let place = self.place(path).ok()?;
        let note = OpenNote::open(&self.store, &place, &self.folder).ok()?;
        note.saved_text().map(str::to_owned)
    }

    /// Puts what is at `from` at `to`.
    fn put(&mut self, from: &Path, to: &Path, replace: bool) -> Result<Moved, Refusal> {
        let mut orphans = Vec::new();
        // Where it is already, or a folder into itself.
        if to.starts_with(from) {
            let path = self.way_to(from);
            return Ok(Moved { path, orphans });
        }
        let taken = self.is_taken(to);
        if taken {
            let folder = self.store.is_folder(from) || self.store.is_folder(to);
            if folder || !replace {
                return Err(taken_at(to, folder));
            }
            // It may be only the place of an open note, with its file gone.
            if self.store.exists(to) {
                self.store.trash(to)?;
            }
        }
        self.store.rename(from, to)?;
        // The lock of a note replaced goes with it.
        self.locked.remove(to);
        self.locked = std::mem::take(&mut self.locked)
            .into_iter()
            .map(|note| moved(&note, from, to).unwrap_or(note))
            .collect();
        if taken {
            orphans = self.close_saved(to);
            for id in &orphans {
                if let Some(note) = self.tabs.get_mut(*id) {
                    note.lose_file();
                }
            }
        }
        let mut written = self.rewrite_images(from, to);
        let ids: Vec<u64> = self.tabs.iter().map(Tab::id).collect();
        for id in ids {
            if let Some(note) = self.tabs.get_mut(id)
                && let Some(place) = note.path().and_then(|path| moved(path, from, to))
            {
                let change = written.remove(&place);
                note.follow(place, change);
            }
        }
        let path = self.way_to(to);
        Ok(Moved { path, orphans })
    }

    /// Puts right the way to the images in the notes at `to`, which were at
    /// `from` (FR-85), and gives what each one written had and has now. One
    /// that cannot be written goes on finding them all the same.
    fn rewrite_images(&self, from: &Path, to: &Path) -> HashMap<PathBuf, (Vec<u8>, Vec<u8>)> {
        let path = self.way_to(to);
        let places = if self.store.is_folder(to) {
            let mut entries = Vec::new();
            let is_note = |name: &str| note_name(name).is_some();
            self.walk(&path, is_note, &mut Vec::new(), &mut entries);
            let notes = entries.into_iter().filter(|entry| !entry.folder);
            notes.map(|entry| self.folder.join(entry.path)).collect()
        } else {
            vec![to.to_owned()]
        };
        let mut written = HashMap::new();
        for place in places {
            if let Some(old) = moved(&place, to, from)
                && let Ok(bytes) = self.store.read(&place)
                && let Some(new) = rewritten(&bytes, &self.folder, &old, &place)
                && self.store.write(&place, &new).is_ok()
            {
                written.insert(place, (bytes, new));
            }
        }
        written
    }

    /// Closes the tabs of the notes at `place` or inside it, and gives those
    /// left open for their unsaved changes.
    fn close_saved(&mut self, place: &Path) -> Vec<u64> {
        let of_place = |tab: &&Tab<OpenNote>| {
            let path = tab.content.path();
            path.is_some_and(|path| path.starts_with(place))
        };
        let (pending, saved): (Vec<_>, Vec<_>) = self
            .tabs
            .iter()
            .filter(of_place)
            .map(|tab| (tab.id(), tab.content.modified))
            .partition(|&(_, modified)| modified);
        for (id, _) in saved {
            self.tabs.close(id, Which::This, OpenNote::default);
        }
        pending.into_iter().map(|(id, _)| id).collect()
    }

    /// The place in `folder` for something called `name`, when it is free.
    fn free_place(
        &self,
        folder: &str,
        name: Result<String, NameError>,
    ) -> Result<PathBuf, Refusal> {
        let place = self.place(folder)?.join(name.map_err(Refusal::Name)?);
        if self.is_taken(&place) {
            let folder = self.store.is_folder(&place);
            return Err(taken_at(&place, folder));
        }
        Ok(place)
    }

    fn place(&self, path: &str) -> io::Result<PathBuf> {
        within(&self.folder, path).ok_or_else(not_found)
    }

    /// The place of a note or folder, which the notes folder itself is not.
    fn item(&self, path: &str) -> io::Result<PathBuf> {
        let place = self.place(path)?;
        if place == self.folder {
            Err(not_found())
        } else {
            Ok(place)
        }
    }

    fn way_to(&self, place: &Path) -> String {
        relative(&self.folder, place).unwrap_or_default()
    }
}

fn not_found() -> io::Error {
    io::ErrorKind::NotFound.into()
}

fn taken_at(place: &Path, folder: bool) -> Refusal {
    let file = place.file_name().unwrap_or_default().to_string_lossy();
    let name = if folder {
        &file
    } else {
        note_name(&file).unwrap_or(&file)
    };
    Refusal::Taken {
        name: name.to_owned(),
        folder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::test_support::Memory;

    /// Notes in `/n`, each file holding its own path.
    fn store(files: &[&str]) -> Memory {
        let store = Memory::default();
        for file in files {
            store.put(&format!("/n/{file}"), file.as_bytes());
        }
        store
    }

    fn desk(store: &Memory) -> Desk<&Memory> {
        Desk::new(store, "/n".into(), "Untitled".to_owned())
    }

    /// Opens notes in tabs 1, 2 and so on.
    fn open(desk: &mut Desk<&Memory>, paths: &[&str]) {
        for path in paths {
            desk.open(&Path::new("/n").join(path)).unwrap();
        }
    }

    fn modify(desk: &mut Desk<&Memory>, id: u64) {
        desk.tabs_mut().get_mut(id).unwrap().modified = true;
    }

    /// The path of each tab's note, with a `*` when it has unsaved changes.
    fn tabs(desk: &Desk<&Memory>) -> Vec<String> {
        desk.tabs()
            .iter()
            .map(|tab| {
                let path = tab.content.path().map(|path| desk.way_to(path));
                let star = if tab.content.modified { "*" } else { "" };
                path.unwrap_or_default() + star
            })
            .collect()
    }

    /// The tree, a `/` after each folder, and a `+` when it holds others.
    fn tree(desk: &Desk<&Memory>) -> Vec<String> {
        desk.tree()
            .into_iter()
            .map(|entry| {
                let folder = if entry.folder { "/" } else { "" };
                let others = if entry.others { "+" } else { "" };
                entry.path + folder + others
            })
            .collect()
    }

    fn at(path: &str) -> Moved {
        Moved {
            path: path.to_owned(),
            orphans: Vec::new(),
        }
    }

    fn is_taken(refusal: Refusal, taken: &str, is_folder: bool) -> bool {
        matches!(refusal, Refusal::Taken { name, folder } if name == taken && folder == is_folder)
    }

    #[test]
    fn the_tree_shows_notes_and_folders_only() {
        let store = store(&[
            "a.md",
            "b/c/d.md",
            "b/photo.png",
            "e/.git/x.md",
            ".hidden.md",
        ]);
        store.create_folder_at("/n/f");
        let desk = desk(&store);
        assert_eq!(
            tree(&desk),
            ["a.md", "b/+", "b/c/", "b/c/d.md", "e/+", "f/"]
        );
    }

    #[test]
    fn a_link_to_a_folder_it_is_in_ends_there() {
        let store = store(&["a/b.md", "c/d.md"]);
        store.link("/n/a/up", "/n");
        store.link("/n/a/z", "/n/c");
        let desk = desk(&store);
        assert_eq!(
            tree(&desk),
            ["a/", "a/b.md", "a/up/+", "a/z/", "a/z/d.md", "c/", "c/d.md"]
        );
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_empty() {
        assert_eq!(desk(&Memory::default()).tree(), []);
    }

    #[test]
    fn notes_and_folders_are_created_where_asked() {
        let store = store(&["a/b.md"]);
        let mut desk = desk(&store);
        assert_eq!(desk.create_note("", " c ").unwrap(), "c.md");
        assert_eq!(desk.create_note("a", "c.md").unwrap(), "a/c.md");
        assert_eq!(desk.create_folder("a", "d").unwrap(), "a/d");
        assert_eq!(store.get("/n/a/c.md").unwrap(), b"");
        assert_eq!(tree(&desk), ["a/", "a/b.md", "a/c.md", "a/d/", "c.md"]);
    }

    #[test]
    fn what_cannot_be_created_changes_nothing() {
        let store = store(&["a/b.md"]);
        let mut desk = desk(&store);
        assert!(is_taken(
            desk.create_note("a", "b").unwrap_err(),
            "b",
            false
        ));
        assert!(is_taken(
            desk.create_folder("", "a").unwrap_err(),
            "a",
            true
        ));
        assert!(matches!(
            desk.create_note("", "x/y"),
            Err(Refusal::Name(NameError::Slash))
        ));
        assert!(matches!(
            desk.create_folder("", " "),
            Err(Refusal::Name(NameError::Empty))
        ));
        assert!(matches!(
            desk.create_note("..", "x"),
            Err(Refusal::Failed(_))
        ));
        store.refuse(true);
        assert!(matches!(desk.create_note("", "x"), Err(Refusal::Failed(_))));
        assert!(matches!(
            desk.create_folder("", "x"),
            Err(Refusal::Failed(_))
        ));
        assert_eq!(tree(&desk), ["a/", "a/b.md"]);
    }

    #[test]
    fn a_note_open_with_its_file_gone_keeps_its_place() {
        let store = store(&["a.md", "b.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a.md"]);
        store.remove("/n/a.md");
        assert!(is_taken(desk.create_note("", "a").unwrap_err(), "a", false));
        assert_eq!(desk.rename("b.md", "a", true).unwrap(), at("a.md"));
        assert_eq!(store.trashed(), [] as [&str; 0], "nothing to send there");
        assert_eq!(store.get("/n/a.md").unwrap(), b"b.md");
        assert_eq!(tabs(&desk), [""], "its tab closed");
    }

    #[test]
    fn open_notes_follow_a_new_name() {
        let store = store(&["a/b.md", "a/c.md", "ab.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a/b.md", "a/c.md", "ab.md"]);
        modify(&mut desk, 2);
        assert_eq!(desk.rename("a", "z", false).unwrap(), at("z"));
        assert_eq!(tabs(&desk), ["z/b.md", "z/c.md*", "ab.md"]);
        assert_eq!(
            desk.rename("z/b.md", "New.md", false).unwrap(),
            at("z/New.md")
        );
        assert_eq!(tabs(&desk), ["z/New.md", "z/c.md*", "ab.md"]);
        assert_eq!(tree(&desk), ["ab.md", "z/", "z/New.md", "z/c.md"]);
        assert!(matches!(
            desk.rename("z", "a/b", false),
            Err(Refusal::Name(NameError::Slash))
        ));
    }

    #[test]
    fn notes_and_folders_move_into_folders() {
        let store = store(&["a/b.md", "c/d.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a/b.md"]);
        assert_eq!(desk.move_into("a/b.md", "c", false).unwrap(), at("c/b.md"));
        assert_eq!(desk.move_into("c", "a", false).unwrap(), at("a/c"));
        assert_eq!(tabs(&desk), ["a/c/b.md"]);
        assert_eq!(desk.move_into("a/c/d.md", "", false).unwrap(), at("d.md"));
        assert_eq!(tree(&desk), ["a/", "a/c/", "a/c/b.md", "d.md"]);
    }

    #[test]
    fn what_stays_in_place_is_not_a_conflict() {
        let store = store(&["a/b.md"]);
        let mut desk = desk(&store);
        assert_eq!(desk.move_into("a/b.md", "a", false).unwrap(), at("a/b.md"));
        assert_eq!(desk.rename("a", "a", true).unwrap(), at("a"));
        assert_eq!(desk.move_into("a", "a", true).unwrap(), at("a"));
        assert_eq!(store.trashed(), [] as [&str; 0]);
        assert_eq!(tree(&desk), ["a/", "a/b.md"]);
    }

    #[test]
    fn a_note_is_replaced_only_when_the_user_says_so() {
        let store = store(&["a.md", "b/a.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["b/a.md", "a.md"]);
        assert!(is_taken(
            desk.move_into("a.md", "b", false).unwrap_err(),
            "a",
            false
        ));
        assert_eq!(store.get("/n/b/a.md").unwrap(), b"b/a.md");
        assert_eq!(desk.move_into("a.md", "b", true).unwrap(), at("b/a.md"));
        assert_eq!(store.trashed(), ["/n/b/a.md"]);
        assert_eq!(store.get("/n/b/a.md").unwrap(), b"a.md");
        assert_eq!(
            tabs(&desk),
            ["b/a.md"],
            "the tab of the one replaced closed"
        );
        assert_eq!(desk.tabs().active().id(), 2);
    }

    #[test]
    fn unsaved_changes_of_a_note_replaced_are_kept() {
        let store = store(&["a.md", "b.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["b.md", "a.md"]);
        modify(&mut desk, 1);
        let moved = desk.rename("a.md", "b", true).unwrap();
        assert_eq!(moved.orphans, [1]);
        assert_eq!(tabs(&desk), ["*", "b.md"]);
        assert_eq!(desk.tabs().get(1).unwrap().saved_text(), None);
    }

    #[test]
    fn folders_are_never_replaced() {
        let store = store(&["a/x.md", "b/a/y.md", "c.md"]);
        let mut desk = desk(&store);
        assert!(is_taken(
            desk.move_into("a", "b", true).unwrap_err(),
            "a",
            true
        ));
        assert!(is_taken(
            desk.rename("a", "c.md", true).unwrap_err(),
            "c.md",
            true
        ));
        store.create_folder_at("/n/d.md");
        assert!(is_taken(
            desk.rename("c.md", "d", true).unwrap_err(),
            "d.md",
            true
        ));
        assert_eq!(store.trashed(), [] as [&str; 0]);
    }

    #[test]
    fn a_disk_that_refuses_changes_nothing() {
        let store = store(&["a.md", "b.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a.md", "b.md"]);
        store.refuse(true);
        desk.rename("a.md", "c", false).unwrap_err();
        desk.rename("a.md", "b", true).unwrap_err();
        desk.delete("a.md").unwrap_err();
        assert_eq!(tabs(&desk), ["a.md", "b.md"]);
    }

    #[test]
    fn deleting_closes_the_notes_with_nothing_unsaved() {
        let store = store(&["a/b.md", "a/c.md", "ab.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a/b.md", "a/c.md", "ab.md"]);
        modify(&mut desk, 2);
        assert_eq!(desk.delete("a").unwrap(), [2]);
        assert_eq!(store.trashed(), ["/n/a"]);
        assert_eq!(tabs(&desk), ["a/c.md*", "ab.md"]);
        assert_eq!(desk.tabs().get(2).unwrap().notice(), Some("gone"));
        assert_eq!(tree(&desk), ["ab.md"]);
    }

    #[test]
    fn the_notes_folder_itself_stays() {
        let store = store(&["a.md"]);
        let mut desk = desk(&store);
        for path in ["", "..", "/n"] {
            desk.delete(path).unwrap_err();
            desk.rename(path, "x", true).unwrap_err();
            desk.move_into(path, "", true).unwrap_err();
        }
        desk.move_into("a.md", "..", true).unwrap_err();
        assert_eq!(tree(&desk), ["a.md"]);
    }

    #[test]
    fn a_note_can_be_read_without_opening_it() {
        let store = store(&["a.md"]);
        store.put("/n/b.md", b"\xff");
        let desk = desk(&store);
        assert_eq!(desk.peek("a.md").as_deref(), Some("a.md"));
        assert_eq!(desk.peek("b.md"), None);
        assert_eq!(desk.peek("../n/a.md"), None);
        assert_eq!(tabs(&desk), [""]);
    }

    fn lock(desk: &mut Desk<&Memory>, paths: &[&str]) {
        for path in paths {
            desk.set_locked(Path::new("/n").join(path), true);
        }
    }

    fn locked(desk: &Desk<&Memory>) -> Vec<String> {
        desk.locked().iter().map(|path| desk.way_to(path)).collect()
    }

    #[test]
    fn a_lock_follows_its_note() {
        let store = store(&["a.md", "b/c.md", "d.md"]);
        let mut desk = desk(&store);
        lock(&mut desk, &["a.md", "b/c.md"]);
        desk.rename("a.md", "z", false).unwrap();
        assert_eq!(locked(&desk), ["b/c.md", "z.md"]);
        desk.rename("b", "e", false).unwrap();
        assert_eq!(locked(&desk), ["e/c.md", "z.md"]);
        desk.move_into("z.md", "e", false).unwrap();
        assert_eq!(locked(&desk), ["e/c.md", "e/z.md"]);
    }

    #[test]
    fn a_lock_goes_with_a_note_replaced_or_deleted() {
        let store = store(&["a.md", "b.md", "c.md", "d/e.md"]);
        let mut desk = desk(&store);
        lock(&mut desk, &["b.md", "c.md", "d/e.md"]);
        desk.rename("a.md", "b", true).unwrap();
        assert_eq!(locked(&desk), ["c.md", "d/e.md"]);
        desk.delete("d").unwrap();
        assert_eq!(locked(&desk), ["c.md"]);
        open(&mut desk, &["c.md"]);
        modify(&mut desk, 1);
        desk.delete("c.md").unwrap();
        assert_eq!(locked(&desk), ["c.md"], "it may be saved there again");
    }

    #[test]
    fn a_lock_goes_on_with_what_a_sync_moves() {
        let store = store(&["a.md", "b.md"]);
        let mut desk = desk(&store);
        let place = |path: &str| Path::new("/n").join(path);
        assert!(!desk.carry_lock(&place("a.md"), &place("z.md")));
        assert!(!desk.drop_lock(&place("a.md")));
        lock(&mut desk, &["a.md"]);
        assert!(desk.carry_lock(&place("a.md"), &place("b.md")));
        assert_eq!(locked(&desk), ["a.md", "b.md"]);
        // One that has it already, and shows, goes on showing.
        open(&mut desk, &["b.md"]);
        desk.tabs_mut().get_mut(1).unwrap().revealed = true;
        assert!(!desk.carry_lock(&place("a.md"), &place("b.md")));
        assert!(desk.tabs().get(1).unwrap().revealed);
        assert!(desk.drop_lock(&place("a.md")));
        assert_eq!(locked(&desk), ["b.md"]);
        assert!(
            !desk.drop_lock(&place("b.md")),
            "it may be saved there again"
        );
        assert_eq!(locked(&desk), ["b.md"]);
    }

    #[test]
    fn locking_hides_only_the_note_locked() {
        let store = store(&["a.md", "b.md"]);
        let mut desk = desk(&store);
        open(&mut desk, &["a.md", "b.md"]);
        for id in [1, 2] {
            desk.tabs_mut().get_mut(id).unwrap().revealed = true;
        }
        lock(&mut desk, &["a.md"]);
        let of = |id| {
            let note = desk.tabs().get(id).unwrap();
            (desk.is_locked(note), note.revealed)
        };
        assert_eq!((of(1), of(2)), ((true, false), (false, true)));
    }

    /// A note with an image, `up` folders under the notes folder.
    fn pictured(up: &str) -> Vec<u8> {
        format!("![]({up}.images/a.png)").into_bytes()
    }

    #[test]
    fn a_note_moved_still_has_the_way_to_its_images() {
        let store = store(&["b/c.md", "d/e.md"]);
        store.put("/n/a.md", &pictured(""));
        store.put("/n/b/f/g.md", &pictured("../../"));
        store.put("/n/b/f/h.png", &pictured("../../"));
        let mut desk = desk(&store);
        desk.move_into("a.md", "b", false).unwrap();
        assert_eq!(store.get("/n/b/a.md").unwrap(), pictured("../"));
        desk.move_into("b", "d", false).unwrap();
        assert_eq!(store.get("/n/d/b/a.md").unwrap(), pictured("../../"));
        assert_eq!(store.get("/n/d/b/f/g.md").unwrap(), pictured("../../../"));
        assert_eq!(store.get("/n/d/b/f/h.png").unwrap(), pictured("../../"));
        assert_eq!(store.get("/n/d/b/c.md").unwrap(), b"b/c.md");
    }

    #[test]
    fn an_open_note_knows_its_file_was_put_right() {
        let store = store(&["b/c.md"]);
        store.put("/n/a.md", &pictured(""));
        store.put("/n/d.md", &pictured(""));
        let mut desk = desk(&store);
        open(&mut desk, &["a.md", "d.md"]);
        desk.tabs_mut().get_mut(1).unwrap().modified = true;
        store.put("/n/d.md", b"![x](.images/a.png)");
        for path in ["a.md", "d.md"] {
            desk.move_into(path, "b", false).unwrap();
        }
        let places = ["/n/b/a.md".into(), "/n/b/d.md".into()];
        assert_eq!(desk.look(&places), [2], "only what another program changed");
        let note = desk.tabs().get(1).unwrap();
        assert!(note.modified);
        assert_eq!(note.saved_text(), Some("![](notebook://a.png)"));
    }
}
