//! The open notes and what is done with them: new ones, saving, closing and
//! what happens to their files meanwhile (FR-27 to FR-34, FR-55).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::notes::{Elsewhere, OpenError, OpenNote, SaveError};
use super::ports::NoteStore;
use crate::domain::names::{EXTENSION, first_free};
use crate::domain::tabs::{Tab, Tabs, Which};

/// What is being closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    /// These tabs, from the one with this id.
    Tabs(u64, Which),
    /// Notebook, with every tab.
    App,
    /// Nothing: an export takes what is on disk, so it asks about unsaved
    /// changes as closing does (FR-75).
    Export,
}

/// What the user said about the unsaved changes of what is being closed
/// (FR-55).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// Save them, then close.
    Save,
    /// Close without them.
    Discard,
    /// Close nothing.
    Cancel,
}

/// What asking to close, or answering about it, led to.
#[derive(Debug)]
pub enum Closed {
    /// It closed: the tabs are gone, or Notebook can go.
    Yes(Closing),
    /// Nothing closed.
    No,
    /// Nothing closed yet: these tabs of it have unsaved changes, and the user
    /// is to say what becomes of them.
    Ask(Closing, Vec<u64>),
    /// Nothing closed, because the note in this tab could not be saved.
    Failed(u64, SaveError),
}

/// What opening a note led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// It was open already, in the tab now shown.
    Already,
    /// It is in this tab now.
    In(u64),
}

/// The open notes, a tab each.
#[derive(Debug)]
pub struct Desk<S> {
    pub(super) store: S,
    /// Where notes are kept.
    pub(super) folder: PathBuf,
    /// The name of a new note, in the user's language.
    untitled: String,
    pub(super) tabs: Tabs<OpenNote>,
    /// What the user was asked about, while there is no answer.
    closing: Option<Closing>,
    /// The notes not to be shown by accident (FR-70).
    pub(super) locked: BTreeSet<PathBuf>,
}

impl<S: NoteStore> Desk<S> {
    /// One new note, with notes kept in `folder` and called `untitled` until
    /// they have a name.
    #[must_use]
    pub fn new(store: S, folder: PathBuf, untitled: String) -> Self {
        Self {
            store,
            folder,
            untitled,
            tabs: Tabs::new(OpenNote::default()),
            closing: None,
            locked: BTreeSet::new(),
        }
    }

    /// Calls new notes `untitled` from now on.
    pub fn call_new(&mut self, untitled: String) {
        self.untitled = untitled;
    }

    /// Where notes are kept.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Takes `folder`, where notes were kept before, and says whether it is
    /// still there.
    pub fn return_to(&mut self, folder: PathBuf) -> bool {
        self.folder = folder;
        self.store.is_folder(&self.folder)
    }

    /// Keeps notes in `folder` from now on, and makes it when it is not there.
    ///
    /// # Errors
    ///
    /// When it cannot be made; notes are then kept where they were.
    pub fn settle_in(&mut self, folder: PathBuf) -> io::Result<()> {
        self.store.create_folder(&folder)?;
        self.folder = folder;
        Ok(())
    }

    /// The notes that are locked (FR-70).
    #[must_use]
    pub const fn locked(&self) -> &BTreeSet<PathBuf> {
        &self.locked
    }

    /// Takes the notes that were locked before.
    pub fn keep_locked(&mut self, notes: BTreeSet<PathBuf>) {
        self.locked = notes;
    }

    /// Locks the note at `path`, which hides it at once if it is in a tab, or
    /// takes its lock away.
    pub fn set_locked(&mut self, path: PathBuf, locked: bool) {
        if locked {
            let ids: Vec<u64> = self.tabs.iter().map(Tab::id).collect();
            for id in ids {
                if let Some(note) = self.tabs.get_mut(id).filter(|n| n.path() == Some(&path)) {
                    note.revealed = false;
                }
            }
            self.locked.insert(path);
        } else {
            self.locked.remove(&path);
        }
    }

    /// Whether `note` is locked.
    #[must_use]
    pub fn is_locked(&self, note: &OpenNote) -> bool {
        note.path().is_some_and(|path| self.locked.contains(path))
    }

    /// The tabs.
    #[must_use]
    pub const fn tabs(&self) -> &Tabs<OpenNote> {
        &self.tabs
    }

    /// The tabs, to show or move one.
    pub const fn tabs_mut(&mut self) -> &mut Tabs<OpenNote> {
        &mut self.tabs
    }

    /// The name `note` goes by.
    #[must_use]
    pub fn name_of(&self, note: &OpenNote) -> String {
        note.name().unwrap_or_else(|| self.untitled.clone())
    }

    /// Opens a new note in a tab of its own (FR-32). Gives the tab's id.
    pub fn add(&mut self) -> u64 {
        self.tabs.add(OpenNote::default())
    }

    /// Opens the note at `path`, or shows its tab when it is open already, by
    /// this path or through a link (FR-28). It takes the place of the tab on
    /// screen when that is a new note with nothing in it.
    ///
    /// # Errors
    ///
    /// As [`OpenNote::open`].
    pub fn open(&mut self, path: &Path) -> Result<Opened, OpenError> {
        let real = self.store.real(path);
        let same = |open: &Path| open == path || self.store.real(open) == real;
        let is_it = |tab: &&Tab<OpenNote>| tab.content.path().is_some_and(same);
        let open = self.tabs.iter().find(is_it).map(Tab::id);
        if let Some(id) = open {
            self.tabs.select(id);
            return Ok(Opened::Already);
        }
        let note = OpenNote::open(&self.store, path, &self.folder)?;
        let shown = self.tabs.active();
        let id = shown.id();
        let blank = shown.content.path().is_none() && !shown.content.modified;
        match self.tabs.get_mut(id).filter(|_| blank) {
            Some(shown) => {
                *shown = note;
                Ok(Opened::In(id))
            }
            None => Ok(Opened::In(self.tabs.add(note))),
        }
    }

    /// Whether `path` is of a note or folder already. The file of an open note
    /// is taken even when it is gone: saved again, it would be in two tabs
    /// (FR-28).
    pub(super) fn is_taken(&self, path: &Path) -> bool {
        self.store.exists(path) || self.files().contains(path)
    }

    /// Saves `text` as the note in tab `id`. A new note goes to the root of
    /// the notes folder, under the first name free (FR-32).
    ///
    /// # Errors
    ///
    /// As [`OpenNote::save`]. A tab that is not there saves nothing.
    pub fn save(&mut self, id: u64, text: String) -> Result<(), SaveError> {
        let in_folder = |name: &str| self.folder.join(format!("{name}.{EXTENSION}"));
        let free = first_free(&self.untitled, |name| self.is_taken(&in_folder(name)));
        let path = in_folder(&free);
        match self.tabs.get_mut(id) {
            Some(note) => note.save(&self.store, text, &self.folder, || path),
            None => Ok(()),
        }
    }

    /// The files of the open notes, to be watched.
    #[must_use]
    pub fn files(&self) -> BTreeSet<PathBuf> {
        let paths = self.tabs.iter().filter_map(|tab| tab.content.path());
        paths.map(Path::to_owned).collect()
    }

    /// Looks again at the files `changed`, and gives the tabs whose note
    /// stands otherwise against its file than before (FR-34).
    pub fn look(&mut self, changed: &[PathBuf]) -> Vec<u64> {
        let ids: Vec<u64> = self.tabs.iter().map(Tab::id).collect();
        ids.into_iter()
            .filter(|&id| {
                self.tabs.get_mut(id).is_some_and(|note| {
                    let is_one = changed.iter().any(|path| note.path() == Some(path));
                    is_one && note.look(&self.store)
                })
            })
            .collect()
    }

    /// Takes what is on disk in place of the note in tab `id`.
    ///
    /// # Errors
    ///
    /// As [`OpenNote::reload`].
    pub fn reload(&mut self, id: u64) -> Result<(), OpenError> {
        self.tabs.get_mut(id).map_or(Ok(()), OpenNote::reload)
    }

    /// Whether the note in tab `id` waits for the user to take the one of
    /// another computer, in Drive (FR-79).
    #[must_use]
    pub fn is_behind(&self, id: u64) -> bool {
        let note = self.tabs.get(id);
        note.is_some_and(|note| note.elsewhere() == Elsewhere::Changed)
    }

    /// The note in tab `id` is to be taken from Drive.
    pub fn expect(&mut self, id: u64) {
        if let Some(note) = self.tabs.get_mut(id) {
            note.stand(Elsewhere::Coming);
        }
    }

    /// Takes which open notes changed in Drive, the files `changed`. Those that
    /// were on their way are here when all that could come `came`: gives their
    /// tabs, each with what taking it from its file led to.
    pub fn compare(
        &mut self,
        changed: &BTreeSet<PathBuf>,
        came: bool,
    ) -> Vec<(u64, Result<(), OpenError>)> {
        let ids: Vec<u64> = self.tabs.iter().map(Tab::id).collect();
        let mut arrived = Vec::new();
        for id in ids {
            let Some(note) = self.tabs.get_mut(id) else {
                continue;
            };
            let has_changed = note.path().is_some_and(|path| changed.contains(path));
            if note.elsewhere() != Elsewhere::Coming {
                note.stand(if has_changed {
                    Elsewhere::Changed
                } else {
                    Elsewhere::Same
                });
            } else if came && !has_changed {
                note.stand(Elsewhere::Same);
                note.look(&self.store);
                arrived.push((id, note.reload()));
            }
        }
        arrived
    }

    /// Nothing more is known of Drive, so no note waits for it.
    pub fn part(&mut self) {
        let ids: Vec<u64> = self.tabs.iter().map(Tab::id).collect();
        for id in ids {
            if let Some(note) = self.tabs.get_mut(id) {
                note.stand(Elsewhere::Same);
            }
        }
    }

    /// Closes `what`, unless there are unsaved changes in it to ask about.
    pub fn close(&mut self, what: Closing) -> Closed {
        let pending = self.pending(what);
        if pending.is_empty() {
            return self.finish(what);
        }
        self.closing = Some(what);
        Closed::Ask(what, pending)
    }

    /// Does as the user said about what is being closed, with the text of
    /// each note to be saved. The notes saved are told to `saved`, also when
    /// a later one fails.
    pub fn answer(
        &mut self,
        choice: Choice,
        mut texts: BTreeMap<u64, String>,
        mut saved: impl FnMut(u64),
    ) -> Closed {
        let Some(what) = self.closing.take() else {
            return Closed::No;
        };
        match choice {
            Choice::Cancel => Closed::No,
            Choice::Discard => self.finish(what),
            Choice::Save => {
                for id in self.pending(what) {
                    // Closing would lose a note with no text to save.
                    let Some(text) = texts.remove(&id) else {
                        return Closed::No;
                    };
                    if let Err(error) = self.save(id, text) {
                        self.tabs.select(id);
                        return Closed::Failed(id, error);
                    }
                    saved(id);
                }
                self.finish(what)
            }
        }
    }

    fn finish(&mut self, what: Closing) -> Closed {
        if let Closing::Tabs(id, which) = what {
            self.tabs.close(id, which, OpenNote::default);
        }
        Closed::Yes(what)
    }

    /// The tabs of `what` with unsaved changes, in the strip's order.
    fn pending(&self, what: Closing) -> Vec<u64> {
        let modified = self.tabs.iter().filter(|tab| tab.content.modified);
        let modified = modified.map(Tab::id);
        match what {
            Closing::Tabs(id, which) => {
                let those = self.tabs.those(id, which);
                modified.filter(|id| those.contains(id)).collect()
            }
            Closing::App | Closing::Export => modified.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::test_support::Memory;

    fn desk(store: &Memory) -> Desk<&Memory> {
        Desk::new(store, "/notes".into(), "Untitled".to_owned())
    }

    fn names(desk: &Desk<&Memory>) -> Vec<String> {
        desk.tabs()
            .iter()
            .map(|tab| desk.name_of(&tab.content))
            .collect()
    }

    #[test]
    fn new_notes_are_named_when_saved() {
        let store = Memory::with("/notes/Untitled 2.md", b"");
        let mut desk = desk(&store);
        assert_eq!(desk.add(), 2);
        assert_eq!(desk.add(), 3);
        assert_eq!(names(&desk), ["Untitled", "Untitled", "Untitled"]);
        desk.save(2, "b".to_owned()).unwrap();
        desk.save(1, "a".to_owned()).unwrap();
        assert_eq!(names(&desk), ["Untitled 3", "Untitled", "Untitled"]);
        assert_eq!(store.get("/notes/Untitled.md").unwrap(), b"b");
        assert_eq!(store.get("/notes/Untitled 3.md").unwrap(), b"a");
        desk.save(2, "c".to_owned()).unwrap();
        assert_eq!(store.get("/notes/Untitled.md").unwrap(), b"c", "the same");
        desk.save(9, "x".to_owned()).unwrap();
    }

    #[test]
    fn the_name_of_an_open_note_is_taken_even_with_its_file_gone() {
        let store = Memory::default();
        let mut desk = desk(&store);
        desk.save(1, "a".to_owned()).unwrap();
        store.remove("/notes/Untitled.md");
        desk.add();
        desk.save(2, "b".to_owned()).unwrap();
        assert_eq!(names(&desk), ["Untitled", "Untitled 2"]);
    }

    #[test]
    fn only_the_notes_whose_file_changed_are_looked_at() {
        let store = Memory::default();
        let mut desk = desk(&store);
        desk.add();
        desk.add();
        desk.save(1, "a".to_owned()).unwrap();
        desk.save(2, "b".to_owned()).unwrap();
        let files: Vec<PathBuf> = desk.files().into_iter().collect();
        assert_eq!(
            files,
            [
                PathBuf::from("/notes/Untitled 2.md"),
                PathBuf::from("/notes/Untitled.md")
            ]
        );
        assert_eq!(desk.look(&files), [] as [u64; 0]);
        store.put("/notes/Untitled.md", b"x");
        store.put("/notes/Untitled 2.md", b"x");
        assert_eq!(desk.look(&files[..1]), [2]);
        assert_eq!(desk.look(&files), [1]);
        desk.reload(1).unwrap();
        assert_eq!(desk.tabs().get(1).unwrap().saved_text(), Some("x"));
        desk.reload(9).unwrap();
    }

    #[test]
    fn an_open_note_is_shown_and_not_opened_again() {
        let store = Memory::with("/notes/a.md", b"a");
        store.put("/notes/b.md", b"b");
        store.link("/notes/link.md", "/notes/a.md");
        let mut desk = desk(&store);
        let mut open = |path: &str| desk.open(Path::new(path)).unwrap();
        assert_eq!(
            open("/notes/a.md"),
            Opened::In(1),
            "in place of the new note"
        );
        assert_eq!(open("/notes/b.md"), Opened::In(2));
        assert_eq!(open("/notes/a.md"), Opened::Already);
        assert_eq!(desk.tabs().active().id(), 1);
        desk.tabs_mut().select(2);
        assert_eq!(
            desk.open(Path::new("/notes/link.md")).unwrap(),
            Opened::Already
        );
        assert_eq!(desk.tabs().active().id(), 1, "the same file");
        store.remove("/notes/b.md");
        assert_eq!(
            desk.open(Path::new("/notes/b.md")).unwrap(),
            Opened::Already
        );
        assert_eq!(names(&desk), ["a", "b"]);
    }

    #[test]
    fn only_a_new_note_with_nothing_in_it_gives_its_place() {
        let store = Memory::with("/notes/a.md", b"a");
        let mut desk = desk(&store);
        desk.tabs_mut().get_mut(1).unwrap().modified = true;
        assert_eq!(desk.open(Path::new("/notes/a.md")).unwrap(), Opened::In(2));
        desk.add();
        desk.open(Path::new("/notes/none.md")).unwrap_err();
        assert_eq!(names(&desk), ["Untitled", "a", "Untitled"], "as it was");
    }

    #[test]
    fn notes_go_to_the_folder_chosen() {
        let store = Memory::default();
        let mut desk = desk(&store);
        store.refuse(true);
        desk.settle_in("/other".into()).unwrap_err();
        assert_eq!(desk.folder(), Path::new("/notes"));
        store.refuse(false);
        desk.settle_in("/other".into()).unwrap();
        assert!((&store).is_folder(Path::new("/other")));
        desk.save(1, "a".to_owned()).unwrap();
        assert_eq!(desk.folder(), Path::new("/other"));
        assert_eq!(store.get("/other/Untitled.md").unwrap(), b"a");
    }

    /// Three new notes, the first and the last with unsaved changes.
    fn pending(store: &Memory) -> Desk<&Memory> {
        let mut desk = desk(store);
        desk.add();
        desk.add();
        for id in [1, 3] {
            desk.tabs_mut().get_mut(id).unwrap().modified = true;
        }
        desk
    }

    fn ids(desk: &Desk<&Memory>) -> Vec<u64> {
        desk.tabs().iter().map(Tab::id).collect()
    }

    fn texts(of: &[u64]) -> BTreeMap<u64, String> {
        of.iter().map(|&id| (id, format!("text {id}"))).collect()
    }

    #[test]
    fn what_has_no_changes_closes_at_once() {
        let store = Memory::default();
        let mut desk = pending(&store);
        let closed = desk.close(Closing::Tabs(2, Which::This));
        assert!(matches!(closed, Closed::Yes(Closing::Tabs(2, Which::This))));
        assert_eq!(ids(&desk), [1, 3]);
        let mut desk = self::desk(&store);
        let closed = desk.close(Closing::App);
        assert!(matches!(closed, Closed::Yes(Closing::App)));
        desk.close(Closing::Tabs(1, Which::This));
        assert_eq!(ids(&desk), [2], "a new note in its place");
    }

    #[test]
    fn unsaved_changes_are_asked_about() {
        let store = Memory::default();
        let mut desk = pending(&store);
        assert!(
            matches!(desk.close(Closing::App), Closed::Ask(Closing::App, asked) if asked == [1, 3])
        );
        assert!(
            matches!(desk.close(Closing::Tabs(3, Which::This)), Closed::Ask(Closing::Tabs(3, Which::This), asked) if asked == [3])
        );
        assert_eq!(ids(&desk), [1, 2, 3]);
    }

    #[test]
    fn only_the_tabs_being_closed_are_asked_about() {
        let store = Memory::default();
        let mut desk = pending(&store);
        let others = Closing::Tabs(1, Which::Others);
        assert!(
            matches!(desk.close(others), Closed::Ask(what, asked) if what == others && asked == [3])
        );
        desk.answer(Choice::Discard, texts(&[]), |_| unreachable!());
        assert_eq!(ids(&desk), [1]);
        assert!(desk.tabs().get(1).unwrap().modified);
    }

    #[test]
    fn cancelling_closes_nothing() {
        let store = Memory::default();
        let mut desk = pending(&store);
        desk.close(Closing::App);
        let closed = desk.answer(Choice::Cancel, texts(&[1, 3]), |_| unreachable!());
        assert!(matches!(closed, Closed::No));
        let late = desk.answer(Choice::Discard, texts(&[]), |_| unreachable!());
        assert!(matches!(late, Closed::No), "nothing is being closed");
        assert_eq!(ids(&desk), [1, 2, 3]);
    }

    #[test]
    fn discarding_closes_without_saving() {
        let store = Memory::default();
        let mut desk = pending(&store);
        desk.close(Closing::Tabs(1, Which::This));
        let closed = desk.answer(Choice::Discard, texts(&[1]), |_| unreachable!());
        assert!(matches!(closed, Closed::Yes(Closing::Tabs(1, Which::This))));
        assert_eq!(ids(&desk), [2, 3]);
        assert_eq!(store.get("/notes/Untitled.md"), None);
    }

    #[test]
    fn saving_names_new_notes_and_closes() {
        let store = Memory::default();
        let mut desk = pending(&store);
        desk.close(Closing::App);
        let mut saved = Vec::new();
        let closed = desk.answer(Choice::Save, texts(&[1, 3]), |id| saved.push(id));
        assert!(matches!(closed, Closed::Yes(Closing::App)));
        assert_eq!(saved, [1, 3]);
        assert_eq!(store.get("/notes/Untitled.md").unwrap(), b"text 1");
        assert_eq!(store.get("/notes/Untitled 2.md").unwrap(), b"text 3");
    }

    #[test]
    fn a_save_that_fails_closes_nothing() {
        let store = Memory::default();
        let mut desk = pending(&store);
        desk.close(Closing::App);
        store.refuse(true);
        let closed = desk.answer(Choice::Save, texts(&[1, 3]), |_| unreachable!());
        assert!(matches!(closed, Closed::Failed(1, _)));
        assert_eq!(desk.tabs().active().id(), 1, "the one to look at");
        assert_eq!(ids(&desk), [1, 2, 3]);
        assert!(desk.tabs().get(1).unwrap().modified);
    }

    #[test]
    fn a_note_with_no_text_to_save_closes_nothing() {
        let store = Memory::default();
        let mut desk = pending(&store);
        desk.close(Closing::App);
        let mut saved = Vec::new();
        let closed = desk.answer(Choice::Save, texts(&[1]), |id| saved.push(id));
        assert!(matches!(closed, Closed::No));
        assert_eq!(saved, [1]);
        assert_eq!(ids(&desk), [1, 2, 3]);
    }
}
