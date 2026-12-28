//! Making the notes here and those in Drive the same (FR-78 to FR-81), by the
//! steps that `domain::sync` says. Whatever is about to be written over or
//! deleted, on either side, is looked at again right before.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::drive::{Drive, Trouble};
use super::ports::{NoteStore, Store, Web};
use crate::domain::names::{EXTENSION, first_free};
use crate::domain::sync::{Here, Item, Step, There, is_synced, placed, plan};

/// What both sides had the last time, kept between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    /// The email of the account.
    pub account: String,
    /// The notes folder here.
    pub folder: PathBuf,
    /// The ID of the folder of the notes in Drive.
    pub root: String,
    /// What there was, by path.
    pub items: BTreeMap<String, Known>,
}

/// A file or a folder that both sides had.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Its ID in Drive.
    pub id: String,
    /// A code of what was in the file; none for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sum: Option<String>,
}

/// Which notes to sync, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// The email of the account.
    pub account: String,
    /// The notes folder here.
    pub folder: PathBuf,
    /// The notes in tabs, by path: nothing is done to them here. One that the
    /// user asked to reload is not among them (FR-79).
    pub open: BTreeSet<String>,
}

/// What came of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// The notes in tabs that changed in Drive, by path, whether or not they
    /// changed here too.
    pub waiting: Vec<String>,
    /// Why something could not be done, which did not keep the rest from it.
    pub failed: Option<String>,
}

/// What a sync does to the files here, for what is known of a note by its path,
/// such as that it is private (FR-70), to go on with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shift {
    /// What is at `to`, or is about to be, is the note at `from` or a copy.
    Follows {
        /// Where the note was.
        from: PathBuf,
        /// Where it is too.
        to: PathBuf,
    },
    /// There is no note here any more.
    Gone(PathBuf),
}

/// The two sides, and what they had.
#[derive(Debug)]
pub struct Syncing<'a, W, S, L> {
    /// Drive.
    pub drive: Drive<'a, W>,
    /// This computer.
    pub store: &'a S,
    /// Where the ledger is.
    pub kept: &'a L,
    /// Gives a code of what is in a file: the MD5, as Drive has it.
    pub sum: fn(&[u8]) -> String,
    /// What the copy of a note that changed on both sides is called after it:
    /// this computer and the day.
    pub copy: String,
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl<W: Web, S: NoteStore, L: Store<Ledger>> Syncing<'_, W, S, L> {
    /// Makes both sides the same, but for the notes in tabs. It stops between
    /// two steps when it `is_over`, and says to `tell` where notes go: before
    /// one is there, and after it is no more where it was.
    ///
    /// # Errors
    ///
    /// When it could not go on. What was done before it stays done,
    /// and the next time goes on from there.
    pub fn run(
        &self,
        scope: &Scope,
        is_over: &dyn Fn() -> bool,
        tell: &dyn Fn(Shift),
    ) -> Result<Synced, Trouble> {
        let here = self.scan(&scope.folder)?;
        let listing = self.drive.list()?;
        let root = match listing.root {
            Some(root) => root,
            None => self.drive.make_root()?,
        };
        let mut there = placed(&listing.files, &root);
        let mut ledger = self.kept.load();
        // What another account, folder or root had says nothing of these. And a
        // folder with nothing in it may be one of a disk that is not there: it
        // is filled again, never taken as everything deleted.
        let is_same = ledger.account == scope.account
            && ledger.folder == scope.folder
            && ledger.root == root
            && !here.is_empty();
        if !is_same {
            ledger = Ledger {
                account: scope.account.clone(),
                folder: scope.folder.clone(),
                root,
                items: BTreeMap::new(),
            };
        }
        let known = ledger.items.iter().map(|(path, known)| {
            let item = known.sum.clone().map_or(Item::Folder, Item::File);
            (path.clone(), (known.id.clone(), item))
        });
        let known: There = known.collect();
        // Whatever the steps are, one that was moved in Drive is the same note.
        let ways: BTreeMap<&String, &String> =
            known.iter().map(|(path, (id, _))| (id, path)).collect();
        for (to, (id, _)) in &there {
            if let Some(from) = ways.get(id).filter(|from| **from != to) {
                tell(Shift::Follows {
                    from: scope.folder.join(from),
                    to: scope.folder.join(to),
                });
            }
        }
        let mut synced = Synced::default();
        for step in plan(&here, &there, &known) {
            if is_over() {
                break;
            }
            match &step {
                Step::Fetch(path) | Step::Clash(path) if scope.open.contains(path) => {
                    synced.waiting.push(path.clone());
                    continue;
                }
                // It is still what the tab shows: this waits for it to close.
                Step::MoveHere(path, _) | Step::TrashHere(path) if scope.open.contains(path) => {
                    continue;
                }
                _ => {}
            }
            let is_news = !matches!(step, Step::Learn(_) | Step::Forget(_));
            match self.take(step, scope, &here, &mut there, &mut ledger, tell) {
                // One that cannot be done does not keep the others from it.
                Err(Trouble::Failed(why)) => synced.failed = synced.failed.or(Some(why)),
                done => done?,
            }
            if is_news {
                self.kept.save(&ledger)?;
            }
        }
        self.kept.save(&ledger)?;
        Ok(synced)
    }

    /// What is in the notes folder. A link is left out, whatever it leads to:
    /// that is not in the folder.
    fn scan(&self, root: &Path) -> Result<Here, Trouble> {
        let mut here = Here::new();
        let mut folders = vec![String::new()];
        let real = self.store.real(root);
        while let Some(folder) = folders.pop() {
            for listed in self.store.list(&root.join(&folder))? {
                let path = if folder.is_empty() {
                    listed.name
                } else {
                    format!("{folder}/{}", listed.name)
                };
                let place = root.join(&path);
                if !is_synced(&path, listed.folder) || self.store.real(&place) != real.join(&path) {
                    continue;
                }
                let item = if listed.folder {
                    folders.push(path.clone());
                    Item::Folder
                } else {
                    Item::File((self.sum)(&self.store.read(&place)?))
                };
                here.insert(path, item);
            }
        }
        Ok(here)
    }

    /// Whether the folders that lead to `path` are of the notes folder. One
    /// that is a link leads out of it.
    fn is_inside(&self, scope: &Scope, path: &str) -> bool {
        let real = self.store.real(&scope.folder);
        let mut folders = Path::new(path).ancestors().skip(1);
        folders.all(|folder| {
            let place = scope.folder.join(folder);
            !self.store.exists(&place) || self.store.real(&place) == real.join(folder)
        })
    }

    /// What is at `path` now.
    fn now(&self, scope: &Scope, path: &str) -> Result<Option<Item>, Trouble> {
        let place = scope.folder.join(path);
        if !self.store.exists(&place) {
            Ok(None)
        } else if self.store.is_folder(&place) {
            Ok(Some(Item::Folder))
        } else {
            Ok(Some(Item::File((self.sum)(&self.store.read(&place)?))))
        }
    }

    fn take(
        &self,
        step: Step,
        scope: &Scope,
        here: &Here,
        there: &mut There,
        ledger: &mut Ledger,
        tell: &dyn Fn(Shift),
    ) -> Result<(), Trouble> {
        match step {
            Step::Learn(path) => {
                if let Some((id, item)) = there.get(&path) {
                    learn(ledger, path, id.clone(), item);
                }
            }
            Step::Forget(path) => {
                ledger.items.remove(&path);
            }
            Step::Send(path) => self.send(path, scope, there, ledger)?,
            Step::MoveThere(from, to) => {
                let Some((id, item)) = there.get(&from).cloned() else {
                    return Ok(());
                };
                let (old, _) = self.folder_there(&from, there, ledger)?;
                let (new, name) = self.folder_there(&to, there, ledger)?;
                self.drive.move_to(&id, &name, &old, &new)?;
                there.remove(&from);
                there.insert(to.clone(), (id.clone(), item.clone()));
                ledger.items.remove(&from);
                learn(ledger, to, id, &item);
            }
            Step::TrashThere(path) => {
                if let Some((id, item)) = there.get(&path).cloned() {
                    let now = self.drive.look(&id)?;
                    let is_back = self.now(scope, &path)?.is_some();
                    // One goes with all that is in it, so it goes last.
                    let way = format!("{path}/");
                    let is_full = there.keys().any(|inside| inside.starts_with(&way));
                    // It changed since, or is here again: the next time says.
                    if is_full || is_back || now.is_some_and(|now| now != item) {
                        return Ok(());
                    }
                    self.drive.trash(&id)?;
                }
                there.remove(&path);
                ledger.items.remove(&path);
            }
            Step::Fetch(path) => {
                let bytes = self.download(&path, there)?;
                if self.is_inside(scope, &path)
                    && self.now(scope, &path)? == here.get(&path).cloned()
                {
                    self.put(path, &bytes, scope, there, ledger)?;
                }
            }
            Step::Clash(path) => {
                // Before anything is moved, so that the note is never missing.
                let bytes = self.download(&path, there)?;
                let place = scope.folder.join(&path);
                let copy = scope.folder.join(self.copy_of(scope, &path));
                tell(Shift::Follows {
                    from: place.clone(),
                    to: copy.clone(),
                });
                self.store.rename(&place, &copy)?;
                self.put(path, &bytes, scope, there, ledger)?;
            }
            Step::MoveHere(from, to) => {
                let is_free = self.is_inside(scope, &to) && self.now(scope, &to)?.is_none();
                if is_free && self.now(scope, &from)? == here.get(&from).cloned() {
                    let place = scope.folder.join(&to);
                    if let Some(folder) = place.parent() {
                        self.store.create_folder(folder)?;
                    }
                    let old = scope.folder.join(&from);
                    self.store.rename(&old, &place)?;
                    tell(Shift::Gone(old));
                    if let Some(known) = ledger.items.remove(&from) {
                        ledger.items.insert(to, known);
                    }
                }
            }
            Step::TrashHere(path) => {
                let place = scope.folder.join(&path);
                let is_as_it_was = self.now(scope, &path)? == here.get(&path).cloned();
                // A folder may have what is not synced, which stays.
                let is_empty = !self.store.is_folder(&place) || self.store.list(&place)?.is_empty();
                let is_gone = match ledger.items.get(&path) {
                    // One that is now at another path is no more at this.
                    Some(known) => {
                        there.values().any(|(id, _)| *id == known.id)
                            || self.drive.look(&known.id)?.is_none()
                    }
                    None => true,
                };
                if is_as_it_was && is_empty && is_gone {
                    self.store.trash(&place)?;
                    ledger.items.remove(&path);
                    tell(Shift::Gone(place));
                }
            }
        }
        Ok(())
    }

    /// Sends what is at `path` now.
    fn send(
        &self,
        path: String,
        scope: &Scope,
        there: &mut There,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let place = scope.folder.join(&path);
        if !self.store.exists(&place) {
            return Ok(());
        }
        let (parent, name) = self.folder_there(&path, there, ledger)?;
        if self.store.is_folder(&place) {
            self.folder_there(&format!("{path}/"), there, ledger)?;
            return Ok(());
        }
        let bytes = self.store.read(&place)?;
        let item = Item::File((self.sum)(&bytes));
        let id = match there.get(&path) {
            Some((id, before)) => {
                // It changed in Drive meanwhile: the next time sees it.
                if self.drive.look(id)?.as_ref() != Some(before) {
                    return Ok(());
                }
                self.drive.update(id, &name, &bytes)?;
                id.clone()
            }
            None => self.drive.create(&name, &parent, &bytes)?,
        };
        there.insert(path.clone(), (id.clone(), item.clone()));
        learn(ledger, path, id, &item);
        Ok(())
    }

    /// The ID of the folder that `path` is in, made in Drive when it is not
    /// there, and the name of `path` in it.
    fn folder_there(
        &self,
        path: &str,
        there: &mut There,
        ledger: &mut Ledger,
    ) -> Result<(String, String), Trouble> {
        let mut parent = ledger.root.clone();
        let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
        let mut way = String::new();
        for folder in folders.split('/').filter(|folder| !folder.is_empty()) {
            if !way.is_empty() {
                way.push('/');
            }
            way.push_str(folder);
            parent = if let Some((id, _)) = there.get(&way) {
                id.clone()
            } else {
                let id = self.drive.make_folder(folder, &parent)?;
                there.insert(way.clone(), (id.clone(), Item::Folder));
                learn(ledger, way.clone(), id.clone(), &Item::Folder);
                id
            };
        }
        Ok((parent, name.to_owned()))
    }

    /// What is in the file at `path` in Drive; nothing for a folder.
    fn download(&self, path: &str, there: &There) -> Result<Vec<u8>, Trouble> {
        let Some((id, Item::File(sum))) = there.get(path) else {
            return Ok(Vec::new());
        };
        let bytes = self.drive.fetch(id)?;
        // It changed again since it was listed, or came broken. Said, so that
        // it is tried again and no one takes it as here.
        if (self.sum)(&bytes) == *sum {
            Ok(bytes)
        } else {
            Err(Trouble::Failed(format!("{path}: MD5")))
        }
    }

    /// Puts at `path` the `bytes` that came from Drive.
    fn put(
        &self,
        path: String,
        bytes: &[u8],
        scope: &Scope,
        there: &There,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let Some((id, item)) = there.get(&path) else {
            return Ok(());
        };
        let place = scope.folder.join(&path);
        match item {
            Item::Folder => self.store.create_folder(&place)?,
            Item::File(_) => self.store.write(&place, bytes)?,
        }
        learn(ledger, path, id.clone(), item);
        Ok(())
    }

    /// The path that the copy of what is at `path` takes, beside it.
    fn copy_of(&self, scope: &Scope, path: &str) -> String {
        let (stem, extension) = path.rsplit_once('.').unwrap_or((path, EXTENSION));
        let file = |stem: &str| format!("{stem}.{extension}");
        let wanted = format!("{stem} ({})", self.copy);
        let is_taken = |stem: &str| self.store.exists(&scope.folder.join(file(stem)));
        file(&first_free(&wanted, is_taken))
    }
}

fn learn(ledger: &mut Ledger, path: String, id: String, item: &Item) {
    let sum = match item {
        Item::File(sum) => Some(sum.clone()),
        Item::Folder => None,
    };
    ledger.items.insert(path, Known { id, sum });
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::application::cloud::Secret;
    use crate::application::test_drive::{FakeDrive, error, sum};
    use crate::application::test_support::{Kept, Memory};

    /// A computer with notes in `/n`.
    struct Computer {
        /// Left behind, so that something can change it in the middle of a sync.
        disk: &'static Memory,
        kept: Kept<Ledger>,
        open: BTreeSet<String>,
        /// How many steps there is time for.
        steps: Cell<usize>,
        /// Where notes went, as `from>to`, or `from>` for one gone, and what
        /// was in the notes folder then.
        shifts: RefCell<Vec<(String, Vec<String>)>>,
    }

    impl Computer {
        /// One with these notes: a path that ends in `/` is of a folder, and
        /// any other has its text after `=`.
        fn with(notes: &[&str]) -> Self {
            let it = Self {
                disk: Box::leak(Box::default()),
                kept: Kept::default(),
                open: BTreeSet::new(),
                steps: Cell::new(usize::MAX),
                shifts: RefCell::default(),
            };
            it.disk.create_folder_at("/n");
            for note in notes {
                it.put(note);
            }
            it
        }

        fn put(&self, note: &str) {
            if let Some((path, text)) = note.split_once('=') {
                self.disk.put(&format!("/n/{path}"), text.as_bytes());
            } else {
                let path = note.trim_end_matches('/');
                self.disk.create_folder_at(&format!("/n/{path}"));
            }
        }

        fn scope(&self) -> Scope {
            Scope {
                account: "ana".to_owned(),
                folder: "/n".into(),
                open: self.open.clone(),
            }
        }

        fn sync(&self, drive: &FakeDrive) -> Result<Synced, Trouble> {
            self.sync_as(drive, &self.scope())
        }

        fn sync_as(&self, drive: &FakeDrive, scope: &Scope) -> Result<Synced, Trouble> {
            let access = Secret("key".to_owned());
            let syncing = Syncing {
                drive: Drive {
                    web: drive,
                    access: &access,
                },
                store: &self.disk,
                kept: &&self.kept,
                sum,
                copy: "pc, 2026-12-28".to_owned(),
            };
            let is_over = || self.steps.replace(self.steps.get().wrapping_sub(1)) == 0;
            let way = |place: &Path| place.strip_prefix("/n").unwrap().display().to_string();
            syncing.run(scope, &is_over, &|shift| {
                let shift = match shift {
                    Shift::Follows { from, to } => format!("{}>{}", way(&from), way(&to)),
                    Shift::Gone(from) => format!("{}>", way(&from)),
                };
                self.shifts.borrow_mut().push((shift, self.tree()));
            })
        }

        /// Syncs with nothing left to do after.
        fn settle(&self, drive: &FakeDrive) {
            assert_eq!(self.sync(drive), Ok(Synced::default()));
            drive.asked.borrow_mut().clear();
            assert_eq!(self.sync(drive), Ok(Synced::default()));
            let asked = drive.asked.borrow();
            assert!(asked.iter().all(|it| it.starts_with("Get")), "{asked:?}");
        }

        /// What is in the notes folder, as [`Computer::with`] takes it.
        fn tree(&self) -> Vec<String> {
            let mut paths = Vec::new();
            let mut folders = vec![String::new()];
            while let Some(way) = folders.pop() {
                for it in (&self.disk).list(&Path::new("/n").join(&way)).unwrap() {
                    let path = format!("{way}{}", it.name);
                    if it.folder {
                        folders.push(format!("{path}/"));
                        paths.push(format!("{path}/"));
                    } else {
                        let bytes = self.disk.get(&format!("/n/{path}")).unwrap();
                        paths.push(format!("{path}={}", String::from_utf8(bytes).unwrap()));
                    }
                }
            }
            paths.sort();
            paths
        }
    }

    const NOTES: [&str; 5] = [".images/", ".images/x.png=i", "A/", "A/b.md=2", "a.md=1"];

    /// Two computers with the same notes, and their Drive.
    fn two() -> (Computer, Computer, FakeDrive) {
        let drive = FakeDrive::default();
        let (one, two) = (Computer::with(&NOTES), Computer::with(&[]));
        one.settle(&drive);
        two.settle(&drive);
        (one, two, drive)
    }

    #[test]
    fn notes_go_to_drive_and_from_there_to_another_computer() {
        let (_, two, drive) = two();
        assert_eq!(drive.tree(), NOTES);
        assert_eq!(two.tree(), NOTES);
        let files = drive.files.borrow();
        let kinds = ["Notebook", "a.md", "x.png"].map(|name| {
            let file = files.iter().find(|it| it.name == name).unwrap();
            (file.parent.as_str(), file.kind.as_str())
        });
        assert_eq!(
            kinds,
            [
                ("mine", "application/vnd.google-apps.folder"),
                ("id001", "text/markdown"),
                ("id002", "image/png")
            ]
        );
    }

    #[test]
    fn a_change_a_new_note_and_a_deleted_one_reach_the_other_computer() {
        let (one, two, drive) = two();
        one.put("a.md=changed");
        one.put("C/D/c.md=new");
        one.put("C/D/");
        one.put("C/");
        one.disk.remove("/n/A/b.md");
        one.settle(&drive);
        assert_eq!(drive.trashed(), ["b.md"]);
        two.settle(&drive);
        let expected = one.tree();
        assert!(expected.contains(&"C/D/c.md=new".to_owned()));
        assert_eq!(two.tree(), expected);
        assert_eq!(two.disk.trashed(), ["/n/A/b.md"]);
    }

    #[test]
    fn what_moves_is_moved_and_not_sent_again() {
        let (one, two, drive) = two();
        let from = Path::new("/n/a.md");
        (&one.disk).rename(from, Path::new("/n/A/z.md")).unwrap();
        one.settle(&drive);
        assert_eq!(drive.trashed(), [""; 0]);
        assert!(drive.tree().contains(&"A/z.md=1".to_owned()));
        two.settle(&drive);
        assert_eq!(two.tree(), one.tree());
        assert_eq!(two.disk.trashed(), [""; 0]);
        // In a folder that is new on both sides.
        two.disk.create_folder_at("/n/N");
        let from = Path::new("/n/A/z.md");
        (&two.disk).rename(from, Path::new("/n/N/y.md")).unwrap();
        two.settle(&drive);
        one.settle(&drive);
        assert_eq!(one.tree(), two.tree());
        assert_eq!(drive.trashed(), [""; 0]);
    }

    #[test]
    fn a_note_changed_on_both_keeps_both() {
        let (one, two, drive) = two();
        one.put("A/b.md=one");
        two.put("A/b.md=two");
        two.put("A/b (pc, 2026-12-28).md=before");
        one.settle(&drive);
        two.sync(&drive).unwrap();
        two.settle(&drive);
        one.settle(&drive);
        assert_eq!(one.tree(), two.tree());
        for note in ["A/b.md=one", "A/b (pc, 2026-12-28) 2.md=two"] {
            assert!(one.tree().contains(&note.to_owned()), "{:?}", one.tree());
        }
    }

    #[test]
    fn a_computer_with_notes_of_its_own_joins_them() {
        let (one, _, drive) = two();
        let three = Computer::with(&["a.md=1", "A/", "A/b.md=mine", "only.md=here"]);
        three.sync(&drive).unwrap();
        three.settle(&drive);
        one.settle(&drive);
        assert_eq!(one.tree(), three.tree());
        for note in ["A/b.md=2", "A/b (pc, 2026-12-28).md=mine", "only.md=here"] {
            assert!(one.tree().contains(&note.to_owned()), "{:?}", one.tree());
        }
        assert_eq!(drive.trashed(), [""; 0]);
    }

    #[test]
    fn nothing_is_done_to_a_note_in_a_tab() {
        let (one, mut two, drive) = two();
        two.put("c.md=1");
        two.settle(&drive);
        one.settle(&drive);
        two.open = ["a.md", "A/b.md", "c.md"].map(str::to_owned).into();
        one.put("a.md=changed");
        one.disk.remove("/n/A/b.md");
        let from = Path::new("/n/c.md");
        (&one.disk).rename(from, Path::new("/n/d.md")).unwrap();
        one.settle(&drive);
        let before = two.tree();
        // Only what changed is told: one moved or deleted there is as it was.
        assert_eq!(two.sync(&drive).unwrap().waiting, ["a.md"]);
        assert_eq!(two.tree(), before);
        // One changed on both sides waits too.
        two.put("a.md=mine");
        assert!(
            two.sync(&drive)
                .unwrap()
                .waiting
                .contains(&"a.md".to_owned())
        );
        assert!(two.tree().contains(&"a.md=mine".to_owned()));
        // Once the user asks for it, what is here goes to a copy beside it.
        two.open.remove("a.md");
        assert_eq!(two.sync(&drive), Ok(Synced::default()));
        let tree = two.tree();
        assert!(tree.contains(&"a.md=changed".to_owned()));
        assert!(tree.contains(&"a (pc, 2026-12-28).md=mine".to_owned()));
        // What changes here alone goes, in a tab or not.
        let (one, _, drive) = self::two();
        one.put("a.md=changed");
        let mut scope = one.scope();
        scope.open.insert("a.md".to_owned());
        assert_eq!(one.sync_as(&drive, &scope), Ok(Synced::default()));
        assert!(drive.tree().contains(&"a.md=changed".to_owned()));
    }

    #[test]
    fn a_folder_with_other_files_in_it_is_not_deleted() {
        let (one, two, drive) = two();
        two.put("A/book.pdf=big");
        one.disk.remove("/n/A/b.md");
        (&one.disk).trash(Path::new("/n/A")).unwrap();
        one.settle(&drive);
        two.sync(&drive).unwrap();
        assert!(two.tree().contains(&"A/book.pdf=big".to_owned()));
        assert_eq!(two.disk.trashed(), ["/n/A/b.md"]);
        assert!(!drive.tree().iter().any(|it| it.contains("pdf")));
    }

    #[test]
    fn an_empty_folder_never_empties_drive() {
        let (one, _, drive) = two();
        // As that of a disk that is not there.
        (&one.disk).trash(Path::new("/n")).unwrap();
        one.disk.create_folder_at("/n");
        one.settle(&drive);
        assert_eq!(drive.tree(), NOTES);
        assert_eq!(one.tree(), NOTES);
    }

    #[test]
    fn what_was_known_of_another_place_deletes_nothing() {
        let same = |scope: &mut Scope| drop(scope.clone());
        let account = |scope: &mut Scope| scope.account = "bia".to_owned();
        let folder = |scope: &mut Scope| scope.folder = "/m".into();
        for (index, change) in [same as fn(&mut Scope), account, folder]
            .into_iter()
            .enumerate()
        {
            let (one, _, drive) = two();
            for place in ["/n", "/m"] {
                one.disk.put(&format!("{place}/only.md"), b"x");
            }
            one.disk.remove("/n/a.md");
            let mut scope = one.scope();
            change(&mut scope);
            one.sync_as(&drive, &scope).unwrap();
            let is_kept = drive.tree().contains(&"a.md=1".to_owned());
            assert_eq!(is_kept, index > 0, "{scope:?}");
        }
        // As when the user sent the folder of the notes to the trash of Drive.
        let (one, _, drive) = two();
        drive.change("Notebook", |it| it.trashed = true);
        one.settle(&drive);
        assert_eq!(drive.tree(), NOTES);
        assert_eq!(one.tree(), NOTES);
    }

    #[test]
    fn links_are_left_out() {
        let one = Computer::with(&["a.md=1", "A/"]);
        one.disk.put("/etc/secret.md", b"x");
        one.disk.link("/n/b.md", "/etc/secret.md");
        one.disk.link("/n/L", "/etc");
        let drive = FakeDrive::default();
        one.sync(&drive).unwrap();
        assert_eq!(drive.tree(), ["A/", "a.md=1"]);
        // But the notes folder may be one.
        one.disk.link("/link", "/n");
        let scope = Scope {
            folder: "/link".into(),
            ..one.scope()
        };
        let drive = FakeDrive::default();
        one.sync_as(&drive, &scope).unwrap();
        assert_eq!(drive.tree(), ["A/", "a.md=1"]);
    }

    #[test]
    fn nothing_is_written_through_a_link() {
        let (one, _, drive) = two();
        let other = Computer::with(&[]);
        other.disk.create_folder_at("/etc");
        other.disk.link("/n/A", "/etc");
        // One that Drive moves goes nowhere outside either.
        other.sync(&drive).unwrap();
        assert_eq!(other.disk.get("/etc/b.md"), None);
        assert_eq!(other.disk.get("/n/a.md"), Some(b"1".to_vec()));
        let from = Path::new("/n/a.md");
        (&one.disk).rename(from, Path::new("/n/A/z.md")).unwrap();
        one.settle(&drive);
        other.sync(&drive).unwrap();
        assert_eq!(other.disk.get("/etc/z.md"), None);
        assert_eq!(other.disk.get("/n/a.md"), Some(b"1".to_vec()));
    }

    #[test]
    fn what_cannot_be_read_or_listed_deletes_nothing() {
        let (one, _, drive) = two();
        one.disk.refuse(true);
        assert!(matches!(one.sync(&drive), Err(Trouble::Failed(_))));
        one.disk.refuse(false);
        for (left, answer, trouble) in [
            (
                0,
                Err("gone".to_owned()),
                Trouble::Offline("gone".to_owned()),
            ),
            (0, Ok(error(401, "authError")), Trouble::SignedOut),
        ] {
            *drive.refuses.borrow_mut() = Some((left, answer));
            assert_eq!(one.sync(&drive), Err(trouble));
        }
        // Not even when only the second page does not come.
        drive.page.set(2);
        *drive.refuses.borrow_mut() = Some((1, Ok(error(500, ""))));
        assert_eq!(one.sync(&drive), Err(Trouble::Busy));
        *drive.refuses.borrow_mut() = None;
        one.settle(&drive);
        assert_eq!(one.tree(), NOTES);
        assert_eq!(drive.tree(), NOTES);
    }

    #[test]
    fn it_goes_on_from_where_it_stopped() {
        for left in 0..12 {
            let drive = FakeDrive::default();
            let one = Computer::with(&NOTES);
            *drive.refuses.borrow_mut() = Some((left, Err("gone".to_owned())));
            one.sync(&drive).ok();
            *drive.refuses.borrow_mut() = None;
            one.settle(&drive);
            assert_eq!(drive.tree(), NOTES, "{left}");
            assert_eq!(drive.trashed(), [""; 0], "{left}");
        }
    }

    /// Has `act` done right before the first request with `asked` in it.
    fn meanwhile(drive: &FakeDrive, asked: &str, act: impl FnOnce(&FakeDrive) + 'static) {
        *drive.meanwhile.borrow_mut() = Some((asked.to_owned(), Box::new(act)));
    }

    #[test]
    fn what_changes_in_drive_meanwhile_is_not_written_over() {
        let (one, _, drive) = two();
        one.put("a.md=mine");
        meanwhile(&drive, "fields=trashed", |drive| {
            drive.change("a.md", |it| it.bytes = b"theirs".to_vec());
        });
        one.sync(&drive).unwrap();
        assert!(drive.tree().contains(&"a.md=theirs".to_owned()));
        // Nor deleted.
        let (one, _, drive) = two();
        one.disk.remove("/n/a.md");
        meanwhile(&drive, "fields=trashed", |drive| {
            drive.change("a.md", |it| it.bytes = b"theirs".to_vec());
        });
        one.sync(&drive).unwrap();
        one.settle(&drive);
        assert!(one.tree().contains(&"a.md=theirs".to_owned()));
    }

    #[test]
    fn a_folder_deleted_here_does_not_take_what_changed_in_it() {
        let (one, _, drive) = two();
        one.disk.remove("/n/A/b.md");
        (&one.disk).trash(Path::new("/n/A")).unwrap();
        meanwhile(&drive, "fields=trashed", |drive| {
            drive.change("b.md", |it| it.bytes = b"theirs".to_vec());
        });
        one.sync(&drive).unwrap();
        assert!(drive.tree().contains(&"A/b.md=theirs".to_owned()));
        one.settle(&drive);
        assert!(one.tree().contains(&"A/b.md=theirs".to_owned()));
    }

    #[test]
    fn it_stops_when_it_is_over() {
        let drive = FakeDrive::default();
        let one = Computer::with(&NOTES);
        one.steps.set(3);
        one.sync(&drive).unwrap();
        assert_eq!(drive.tree(), NOTES[..3]);
        one.steps.set(usize::MAX);
        one.settle(&drive);
        assert_eq!(drive.tree(), NOTES);
    }

    #[test]
    fn one_that_cannot_be_sent_does_not_stop_the_others() {
        let drive = FakeDrive::default();
        let one = Computer::with(&["a.md=1", "b.md=2", "c.md=3"]);
        meanwhile(&drive, "uploadType", |drive| {
            *drive.refuses.borrow_mut() = Some((0, Ok(error(400, "badName"))));
        });
        *drive.once.borrow_mut() = true;
        let failed = Synced {
            failed: Some("HTTP 400 badName".to_owned()),
            ..Synced::default()
        };
        assert_eq!(one.sync(&drive), Ok(failed));
        assert_eq!(drive.tree(), ["b.md=2", "c.md=3"]);
    }

    #[test]
    fn what_drive_does_not_list_but_still_has_is_not_deleted_here() {
        let (one, _, drive) = two();
        let hidden = drive.files.borrow().iter().position(|it| it.name == "a.md");
        drive.files.borrow_mut()[hidden.unwrap()].trashed = true;
        meanwhile(&drive, "fields=trashed", move |drive| {
            drive.files.borrow_mut()[hidden.unwrap()].trashed = false;
        });
        one.sync(&drive).unwrap();
        assert_eq!(one.tree(), NOTES);
        assert_eq!(one.disk.trashed(), [""; 0]);
    }

    #[test]
    fn what_changes_here_meanwhile_is_not_written_over() {
        let (one, two, drive) = two();
        one.put("a.md=theirs");
        one.put("A/b.md=theirs");
        one.settle(&drive);
        // As the first of them comes, the user saves the other.
        let disk = two.disk;
        meanwhile(&drive, "alt=media", |_| disk.put("/n/a.md", b"mine"));
        two.sync(&drive).unwrap();
        let tree = two.tree();
        assert!(tree.contains(&"A/b.md=theirs".to_owned()), "{tree:?}");
        assert!(tree.contains(&"a.md=mine".to_owned()), "{tree:?}");
    }

    #[test]
    fn a_folder_deleted_on_one_computer_goes_to_the_trash_of_the_other() {
        let (one, two, drive) = two();
        (&one.disk).trash(Path::new("/n/A")).unwrap();
        one.settle(&drive);
        two.settle(&drive);
        assert_eq!(two.tree(), one.tree());
        assert_eq!(two.disk.trashed(), ["/n/A/b.md", "/n/A"]);
    }

    #[test]
    fn what_was_done_before_the_connection_ended_is_remembered() {
        let drive = FakeDrive::default();
        let one = Computer::with(&["a.md=1", "b.md=2"]);
        // The list, the folder and the first note.
        *drive.refuses.borrow_mut() = Some((3, Err("gone".to_owned())));
        let gone = Trouble::Offline("gone".to_owned());
        assert_eq!(one.sync(&drive), Err(gone));
        let known: Vec<String> = one.kept.value.borrow().items.keys().cloned().collect();
        assert_eq!(known, ["a.md"]);
    }

    #[test]
    fn what_comes_broken_is_not_written() {
        let (one, two, drive) = two();
        one.put("a.md=changed");
        one.settle(&drive);
        meanwhile(&drive, "alt=media", |drive| {
            drive.change("a.md", |it| it.bytes = b"again".to_vec());
        });
        let failed = Some("a.md: MD5".to_owned());
        assert_eq!(two.sync(&drive).unwrap().failed, failed);
        assert_eq!(two.tree(), NOTES);
        two.settle(&drive);
        assert!(two.tree().contains(&"a.md=again".to_owned()));
        // Nor is what is here moved to make room for it.
        two.put("a.md=mine");
        one.settle(&drive);
        one.put("a.md=theirs");
        one.settle(&drive);
        meanwhile(&drive, "alt=media", |drive| {
            drive.change("a.md", |it| it.bytes = b"broken".to_vec());
        });
        let before = two.tree();
        assert_eq!(two.sync(&drive).unwrap().failed, failed);
        assert_eq!(two.tree(), before);
        two.sync(&drive).unwrap();
        two.settle(&drive);
        assert!(two.tree().contains(&"a.md=broken".to_owned()));
        assert!(
            two.tree()
                .contains(&"a (pc, 2026-12-28).md=mine".to_owned())
        );
    }

    /// What was told while `computer` synced.
    fn shifts(computer: &Computer, drive: &FakeDrive) -> Vec<String> {
        computer.shifts.borrow_mut().clear();
        computer.sync(drive).unwrap();
        let shifts = computer.shifts.borrow();
        shifts.iter().map(|(shift, _)| shift.clone()).collect()
    }

    #[test]
    fn it_says_where_the_notes_go() {
        let (one, two, drive) = two();
        assert_eq!(shifts(&two, &drive), [""; 0]);
        // Moved, in a folder of its own, and changed there too.
        let rename = |from: &str, to: &str| {
            let place = |path| Path::new("/n").join(path);
            (&one.disk).rename(&place(from), &place(to)).unwrap();
        };
        rename("a.md", "z.md");
        one.settle(&drive);
        one.put("z.md=changed");
        one.settle(&drive);
        assert_eq!(shifts(&two, &drive), ["a.md>z.md", "a.md>"]);
        // Said before it is there, and after it is not where it was.
        let has = |tree: &[String], path: &str| tree.iter().any(|it| it.starts_with(path));
        let told = two.shifts.borrow().clone();
        assert!(!has(&told[0].1, "z.md") && has(&told[0].1, "a.md"));
        assert!(has(&told[1].1, "z.md") && !has(&told[1].1, "a.md"));
        // With a change here that was not sent, both stay.
        rename("z.md", "y.md");
        one.settle(&drive);
        two.put("z.md=mine");
        assert_eq!(shifts(&two, &drive), ["z.md>y.md"]);
        one.sync(&drive).unwrap();
        one.settle(&drive);
        // One changed on both sides has a copy.
        one.put("y.md=theirs");
        one.settle(&drive);
        two.put("y.md=mine");
        let copy = "y.md>y (pc, 2026-12-28).md";
        assert_eq!(shifts(&two, &drive), [copy]);
        assert!(!has(&two.shifts.borrow()[0].1, "y (pc"));
        // And one deleted there goes.
        two.settle(&drive);
        one.settle(&drive);
        one.disk.remove("/n/y.md");
        one.settle(&drive);
        assert_eq!(shifts(&two, &drive), ["y.md>"]);
    }

    #[test]
    fn a_note_saved_while_it_comes_is_not_written_over() {
        let (one, two, drive) = two();
        one.put("a.md=theirs");
        one.settle(&drive);
        let disk = two.disk;
        meanwhile(&drive, "alt=media", |_| disk.put("/n/a.md", b"mine"));
        two.sync(&drive).unwrap();
        assert!(two.tree().contains(&"a.md=mine".to_owned()));
        two.sync(&drive).unwrap();
        two.settle(&drive);
        let tree = two.tree();
        assert!(tree.contains(&"a.md=theirs".to_owned()), "{tree:?}");
        assert!(tree.contains(&"a (pc, 2026-12-28).md=mine".to_owned()));
    }

    #[test]
    fn whatever_is_done_on_two_computers_they_end_the_same_and_lose_nothing() {
        for seed in 1..=60_u64 {
            let (one, two, drive) = two();
            let mut chance = seed;
            let mut next = |most: u64| {
                chance = chance
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (chance >> 33) % most
            };
            let paths = ["a.md", "A/b.md", "c.md", "B/d.md", "B/C/e.md", "A/a.md"];
            let mut written = 0;
            let mut newest = BTreeSet::new();
            for _ in 0..25 {
                let computer = if next(2) == 0 { &one } else { &two };
                let pick = |at: u64| paths[usize::try_from(at).unwrap()];
                let path = format!("/n/{}", pick(next(6)));
                match next(5) {
                    0 | 1 => {
                        written += 1;
                        let text = format!("text{written}");
                        // What was there was seen by who wrote over it.
                        if let Some(old) = computer.disk.get(&path) {
                            newest.remove(&String::from_utf8(old).unwrap());
                        }
                        computer.disk.put(&path, text.as_bytes());
                        newest.insert(text);
                    }
                    2 => {
                        let to = format!("/n/{}", pick(next(6)));
                        let bytes = computer.disk.get(&path);
                        if let Some(bytes) = bytes.filter(|_| computer.disk.get(&to).is_none()) {
                            computer.disk.remove(&path);
                            computer.disk.put(&to, &bytes);
                        }
                    }
                    3 => {
                        if let Some(old) = computer.disk.get(&path) {
                            newest.remove(&String::from_utf8(old).unwrap());
                            computer.disk.remove(&path);
                        }
                    }
                    _ => {
                        computer.sync(&drive).unwrap();
                    }
                }
            }
            for _ in 0..3 {
                one.sync(&drive).unwrap();
                two.sync(&drive).unwrap();
            }
            one.settle(&drive);
            two.settle(&drive);
            assert_eq!(one.tree(), two.tree(), "{seed}");
            assert_eq!(one.tree(), drive.tree(), "{seed}");
            let there: BTreeSet<String> = one
                .tree()
                .iter()
                .filter_map(|it| Some(it.split_once('=')?.1.to_owned()))
                .collect();
            let lost: Vec<&String> = newest.difference(&there).collect();
            assert!(lost.is_empty(), "{seed}: {lost:?}");
        }
    }
}
