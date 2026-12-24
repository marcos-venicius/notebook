//! One open note: reading it, writing it back with nothing lost (FR-12), and
//! how it stands against its file (FR-31, FR-34).

use std::io;
use std::path::{Path, PathBuf};

use super::ports::NoteStore;
use crate::domain::note_text::{NotUtf8, NoteText};

/// Why a note could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// The file could not be read.
    Unreadable(io::Error),
    /// The file is not UTF-8 text: shown as text, some of it would be lost.
    NotText,
}

/// Why a note could not be saved.
#[derive(Debug)]
pub enum SaveError {
    /// The file could not be written, and is as it was.
    Unwritable(io::Error),
    /// The file changed on disk, and the user has not said yet whether what
    /// is there may be lost.
    Changed,
}

/// How the file of an open note stands against what the note was read from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Disk {
    /// As it was read or saved. A new note, which has no file, is so too.
    #[default]
    Same,
    /// It holds something else, which is here.
    Changed(Vec<u8>),
    /// It is no longer there.
    Gone,
}

/// A note in a tab. Its text lives in the page, which says when it is not
/// what was saved.
#[derive(Debug, Default)]
pub struct OpenNote {
    /// Its file; none for a new note not saved yet.
    path: Option<PathBuf>,
    /// How its file writes its text.
    form: NoteText,
    /// What its file held when it was last read or saved.
    known: Vec<u8>,
    disk: Disk,
    /// The user was told the file is gone, and closed the notice.
    told: bool,
    /// Whether it has changes not saved (FR-31).
    pub modified: bool,
    /// Whether the user asked to see it although it is locked (FR-70).
    pub revealed: bool,
}

impl OpenNote {
    /// The note at `path`.
    ///
    /// # Errors
    ///
    /// When it cannot be read, or is not UTF-8 text.
    pub fn open(store: &impl NoteStore, path: &Path) -> Result<Self, OpenError> {
        let known = store.read(path).map_err(OpenError::Unreadable)?;
        Ok(Self {
            path: Some(path.to_owned()),
            form: decode(known.clone())?,
            known,
            ..Self::default()
        })
    }

    /// Its file.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Its name: its file's, without the extension.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        let stem = self.path()?.file_stem()?;
        Some(stem.to_string_lossy().into_owned())
    }

    /// The text of what is on disk, which the note is compared with to know
    /// if it has changes. None when the file is gone: whatever is in the note
    /// is then nowhere else.
    #[must_use]
    pub fn saved_text(&self) -> Option<&str> {
        (self.disk != Disk::Gone).then(|| self.form.text())
    }

    /// What there is to tell of the file (FR-34).
    #[must_use]
    pub fn notice(&self) -> Option<&'static str> {
        match self.disk {
            Disk::Changed(_) => Some("changed"),
            Disk::Gone if !self.told => Some("gone"),
            Disk::Gone | Disk::Same => None,
        }
    }

    /// Looks at the file again, and says whether how it stands changed.
    pub fn look(&mut self, store: &impl NoteStore) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let disk = match store.read(path) {
            Ok(bytes) if bytes == self.known => Disk::Same,
            Ok(bytes) => Disk::Changed(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Disk::Gone,
            // It is there but cannot be read now: nothing new to tell.
            Err(_) => return false,
        };
        let new = disk != self.disk;
        if new {
            self.disk = disk;
            self.told = false;
        }
        new
    }

    /// Saves `text` in the note's file or, for a new note, in `path`.
    ///
    /// # Errors
    ///
    /// When the file cannot be written, or changed on disk with no answer
    /// from the user yet; it is then as it was.
    pub fn save(
        &mut self,
        store: &impl NoteStore,
        text: String,
        path: impl FnOnce() -> PathBuf,
    ) -> Result<(), SaveError> {
        self.look(store);
        if matches!(self.disk, Disk::Changed(_)) {
            return Err(SaveError::Changed);
        }
        let path = self.path.clone().unwrap_or_else(path);
        let mut form = self.form.clone();
        form.set_text(text);
        let bytes = form.encode();
        store.write(&path, &bytes).map_err(SaveError::Unwritable)?;
        self.path = Some(path);
        self.form = form;
        self.known = bytes;
        self.disk = Disk::Same;
        self.modified = false;
        Ok(())
    }

    /// Takes what is on disk in place of the note.
    ///
    /// # Errors
    ///
    /// When what is there is not UTF-8 text; the note is then as it was.
    pub fn reload(&mut self) -> Result<(), OpenError> {
        if let Disk::Changed(bytes) = &self.disk {
            self.form = decode(bytes.clone())?;
            self.accept();
            self.modified = false;
        }
        Ok(())
    }

    /// Keeps the note as it is in the page. Saving then writes over what is
    /// on disk, which is now what the note is compared with.
    pub fn keep(&mut self) {
        if let Disk::Changed(bytes) = &self.disk {
            // The file is written as the note was, whatever it is now. What
            // is not text is no text of a note's: any note differs from it.
            let text = decode(bytes.clone()).map(|form| form.text().to_owned());
            self.form.set_text(text.unwrap_or_default());
            self.accept();
        }
        self.told = true;
    }

    /// Its file is now at `path`, moved there by Notebook (FR-51).
    pub fn follow(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    /// Its file is gone and its place is another note's: it is a new note
    /// again, which only the page has.
    pub fn lose_file(&mut self) {
        self.path = None;
        self.disk = Disk::Gone;
        self.told = true;
    }

    fn accept(&mut self) {
        if let Disk::Changed(bytes) = std::mem::take(&mut self.disk) {
            self.known = bytes;
        }
    }
}

fn decode(bytes: Vec<u8>) -> Result<NoteText, OpenError> {
    NoteText::decode(bytes).map_err(|NotUtf8| OpenError::NotText)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::test_support::Memory;

    const PATH: &str = "/notes/A note.md";

    fn path() -> &'static Path {
        Path::new(PATH)
    }

    fn no_path() -> PathBuf {
        unreachable!("the note has a file")
    }

    fn open(store: &Memory) -> OpenNote {
        OpenNote::open(&store, path()).unwrap()
    }

    #[test]
    fn a_note_has_the_name_of_its_file() {
        let store = Memory::with(PATH, b"a");
        let note = open(&store);
        assert_eq!(note.name().as_deref(), Some("A note"));
        assert_eq!(note.path(), Some(path()));
        assert_eq!(note.saved_text(), Some("a"));
        assert_eq!(note.notice(), None);
        assert!(!note.modified);
    }

    #[test]
    fn a_new_note_has_no_file() {
        let mut note = OpenNote::default();
        assert_eq!(note.name(), None);
        assert_eq!(note.saved_text(), Some(""));
        assert!(!note.look(&&Memory::default()), "nothing to look at");
        assert_eq!(note.notice(), None);
    }

    #[test]
    fn an_edited_note_is_saved_with_its_line_endings() {
        let store = Memory::with(PATH, b"# a\r\nb\r\n");
        let mut note = open(&store);
        assert_eq!(note.saved_text(), Some("# a\nb\n"));
        note.modified = true;
        note.save(&&store, "# a\nc\nd\n".to_owned(), no_path)
            .unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"# a\r\nc\r\nd\r\n");
        assert!(!note.modified);
        assert_eq!(note.saved_text(), Some("# a\nc\nd\n"));
        assert!(!note.look(&&store), "its own save is no news");
    }

    #[test]
    fn a_new_note_is_saved_where_it_is_told() {
        let store = Memory::default();
        let mut note = OpenNote::default();
        note.save(&&store, "a".to_owned(), || path().to_owned())
            .unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"a");
        assert_eq!(note.path(), Some(path()));
    }

    #[test]
    fn a_file_that_is_not_text_is_not_opened() {
        let store = Memory::with(PATH, b"caf\xe9");
        let error = OpenNote::open(&&store, path()).unwrap_err();
        assert!(matches!(error, OpenError::NotText));
        let error = OpenNote::open(&&Memory::default(), path()).unwrap_err();
        assert!(
            matches!(error, OpenError::Unreadable(error) if error.kind() == io::ErrorKind::NotFound)
        );
    }

    #[test]
    fn a_save_that_fails_leaves_the_changes_pending() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        note.modified = true;
        store.refuse(true);
        let error = note.save(&&store, "b".to_owned(), no_path).unwrap_err();
        assert!(matches!(error, SaveError::Unwritable(_)));
        assert!(note.modified);
        assert_eq!(note.saved_text(), Some("a"));
        let mut new = OpenNote::default();
        new.save(&&store, "b".to_owned(), || path().to_owned())
            .unwrap_err();
        assert_eq!(new.path(), None, "still a new note");
    }

    #[test]
    fn a_change_on_disk_is_told_once() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        assert!(!note.look(&&store));
        store.put(PATH, b"b");
        assert!(note.look(&&store));
        assert_eq!(note.notice(), Some("changed"));
        assert!(!note.look(&&store), "the same change");
        store.put(PATH, b"c");
        assert!(note.look(&&store), "another one");
        store.put(PATH, b"a");
        assert!(note.look(&&store));
        assert_eq!(note.notice(), None, "back to what it was");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_gone() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        store.refuse(true);
        assert!(!note.look(&&store));
        assert_eq!(note.notice(), None);
    }

    #[test]
    fn a_change_not_answered_is_never_written_over() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        store.put(PATH, b"theirs");
        let error = note.save(&&store, "mine".to_owned(), no_path).unwrap_err();
        assert!(matches!(error, SaveError::Changed));
        assert_eq!(store.get(PATH).unwrap(), b"theirs");
        assert_eq!(note.notice(), Some("changed"), "and is told of");
    }

    #[test]
    fn reloading_takes_what_is_on_disk() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        note.modified = true;
        store.put(PATH, b"b\r\nc\r\n");
        note.look(&&store);
        note.reload().unwrap();
        assert_eq!(note.saved_text(), Some("b\nc\n"));
        assert_eq!(note.notice(), None);
        assert!(!note.modified);
        assert!(!note.look(&&store));
        note.save(&&store, "d\n".to_owned(), no_path).unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"d\r\n");
    }

    #[test]
    fn reloading_what_is_not_text_changes_nothing() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        note.modified = true;
        store.put(PATH, b"caf\xe9");
        note.look(&&store);
        assert!(matches!(note.reload(), Err(OpenError::NotText)));
        assert_eq!(note.saved_text(), Some("a"));
        assert_eq!(note.notice(), Some("changed"));
        assert!(note.modified);
    }

    #[test]
    fn keeping_the_note_lets_it_be_saved_over_the_file() {
        let store = Memory::with(PATH, b"a\r\n");
        let mut note = open(&store);
        store.put(PATH, b"theirs\n");
        note.look(&&store);
        note.keep();
        assert_eq!(note.notice(), None);
        assert_eq!(note.saved_text(), Some("theirs\n"), "what is on disk");
        assert!(!note.look(&&store));
        note.save(&&store, "mine\n".to_owned(), no_path).unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"mine\r\n", "as the note was");
    }

    #[test]
    fn keeping_the_note_over_what_is_not_text() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        store.put(PATH, b"caf\xe9");
        note.look(&&store);
        note.keep();
        assert_eq!(note.saved_text(), Some(""));
        note.save(&&store, "a".to_owned(), no_path).unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"a");
    }

    #[test]
    fn a_file_that_is_gone_is_written_again() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        store.remove(PATH);
        assert!(note.look(&&store));
        assert_eq!(note.notice(), Some("gone"));
        assert_eq!(note.saved_text(), None, "the note is only here");
        note.keep();
        assert_eq!(note.notice(), None);
        assert_eq!(note.saved_text(), None, "and still is");
        assert!(!note.look(&&store));
        note.save(&&store, "a".to_owned(), no_path).unwrap();
        assert_eq!(store.get(PATH).unwrap(), b"a");
        assert_eq!(note.saved_text(), Some("a"));
        store.remove(PATH);
        note.look(&&store);
        assert_eq!(note.notice(), Some("gone"), "told again");
    }

    #[test]
    fn a_file_that_comes_back_is_the_same() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        store.remove(PATH);
        note.look(&&store);
        store.put(PATH, b"a");
        assert!(note.look(&&store));
        assert_eq!(note.notice(), None);
        assert_eq!(note.saved_text(), Some("a"));
    }

    #[test]
    fn a_note_follows_its_file() {
        let store = Memory::with("/notes/B.md", b"a");
        let mut note = open(&Memory::with(PATH, b"a"));
        note.follow("/notes/B.md".into());
        assert_eq!(note.name().as_deref(), Some("B"));
        assert!(!note.look(&&store));
    }

    #[test]
    fn a_note_that_lost_its_file_is_a_new_one() {
        let store = Memory::with(PATH, b"a\r\n");
        let mut note = open(&store);
        note.modified = true;
        note.lose_file();
        assert_eq!(note.name(), None);
        assert_eq!(note.saved_text(), None, "it is only here");
        assert_eq!(note.notice(), None);
        note.save(&&store, "b\n".to_owned(), || "/notes/B.md".into())
            .unwrap();
        assert_eq!(store.get("/notes/B.md").unwrap(), b"b\r\n");
        assert_eq!(store.get(PATH).unwrap(), b"a\r\n");
        assert_eq!(note.saved_text(), Some("b\n"));
    }

    #[test]
    fn reloading_with_nothing_new_does_nothing() {
        let store = Memory::with(PATH, b"a");
        let mut note = open(&store);
        note.modified = true;
        note.reload().unwrap();
        assert!(note.modified);
    }
}
