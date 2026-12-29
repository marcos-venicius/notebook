//! Making the notes here and those in Drive the same (FR-78 to FR-81), by the
//! steps that `domain::sync` says. Whatever is about to be written over or
//! deleted, on either side, is looked at again right before.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::drive::{Drive, Trouble};
use super::ports::{NoteStore, Store, Web};
use crate::domain::names::{EXTENSION, first_free};
use crate::domain::sync::{
    Fix, Here, Item, Placed, Step, There, carry, is_in, is_like, is_synced, placed, plan,
};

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
    /// The folders that another disk was at.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disks: BTreeSet<String>,
}

impl Ledger {
    /// What both sides had, as [`plan`] takes it.
    fn known(&self) -> There {
        let known = self.items.iter().map(|(path, known)| {
            let item = known.sum.clone().map_or(Item::Folder, Item::File);
            (path.clone(), (known.id.clone(), item))
        });
        known.collect()
    }
}

/// What is in the notes folder.
#[derive(Debug, Default)]
struct Scanned {
    here: Here,
    /// The folders that another disk is at.
    disks: BTreeSet<String>,
    /// What could not be read, which is left as it is on both sides.
    unread: Vec<String>,
    /// Why the first of them could not.
    failed: Option<String>,
}

/// What each step of a sync goes by.
struct Turn<'a> {
    scope: &'a Scope,
    here: &'a Here,
    /// What Drive had before any step.
    there: There,
    /// What was in each note that is about to go to the trash here.
    going: Vec<(PathBuf, Vec<u8>)>,
    /// The notes here that are private, as they are now.
    private: &'a RefCell<BTreeSet<PathBuf>>,
    /// The IDs of those that are private in Drive.
    marked: RefCell<BTreeSet<String>>,
    tell: &'a dyn Fn(Shift),
}

/// A file or a folder that both sides had.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Its ID in Drive.
    pub id: String,
    /// A code of what was in the file; none for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sum: Option<String>,
    /// Whether it was private on both sides (FR-82).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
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
    /// The notes here that are private (FR-70).
    pub private: BTreeSet<PathBuf>,
    /// How many [`Shift`]s were in that when it was taken: a sync may tell more
    /// before this one starts.
    pub seen: usize,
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
    /// The note here, or about to be, is private (FR-82).
    Private(PathBuf),
    /// The note here is no longer private.
    Public(PathBuf),
}

impl Shift {
    /// Does to the notes that are `private` what this says.
    pub fn apply(&self, private: &mut BTreeSet<PathBuf>) {
        match self {
            Self::Follows { from, to } => {
                if private.contains(from) {
                    private.insert(to.clone());
                }
            }
            Self::Private(place) => {
                private.insert(place.clone());
            }
            Self::Gone(place) | Self::Public(place) => {
                private.remove(place);
            }
        }
    }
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
        let Scanned {
            here,
            disks,
            unread,
            failed,
        } = self.scan(&scope.folder)?;
        let private = RefCell::new(scope.private.clone());
        let tell = &|shift: Shift| {
            shift.apply(&mut private.borrow_mut());
            tell(shift);
        };
        let listing = self.drive.list()?;
        let root = match listing.root {
            Some(root) => root,
            None => self.drive.make_root()?,
        };
        let mut placed = placed(&listing.files, &root);
        let mut ledger = self.remembered(scope, root, &here, disks);
        let known = ledger.known();
        // Whatever the steps are, one that was moved in Drive is the same note.
        let ways: BTreeMap<&String, &String> =
            known.iter().map(|(path, (id, _))| (id, path)).collect();
        for (to, (id, _)) in &placed.there {
            // Another that is there still has to go, and would take it along.
            let is_free = !here.contains_key(to);
            if let Some(from) = ways.get(id).filter(|from| **from != to && is_free) {
                tell(Shift::Follows {
                    from: scope.folder.join(from),
                    to: scope.folder.join(to),
                });
            }
        }
        self.find_renamed(scope, &here, &known, &listing.private, &ledger, tell);
        let mut synced = Synced {
            failed,
            ..Synced::default()
        };
        for fix in std::mem::take(&mut placed.fixes) {
            if is_over() {
                return Ok(synced);
            }
            match self.fix(fix) {
                Err(Trouble::Failed(why)) => synced.failed = synced.failed.or(Some(why)),
                done => done?,
            }
        }
        let is_read = |path: &String| !unread.iter().any(|it| is_in(path, it));
        let read = |side: &There| -> There {
            let side = side.iter().filter(|(path, _)| is_read(path));
            side.map(|(path, it)| (path.clone(), it.clone())).collect()
        };
        let ours: Here = here
            .clone()
            .into_iter()
            .filter(|it| is_read(&it.0))
            .collect();
        let steps = plan(&ours, &read(&placed.there), &read(&known));
        let going = steps.iter().filter_map(|step| match step {
            // A folder has nothing to read.
            Step::TrashHere(path) => {
                let place = scope.folder.join(path);
                let bytes = self.store.read(&place).ok()?;
                Some((place, bytes))
            }
            _ => None,
        });
        let turn = Turn {
            scope,
            here: &here,
            there: placed.there.clone(),
            going: going.collect(),
            private: &private,
            marked: RefCell::new(listing.private),
            tell,
        };
        for step in steps {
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
            match self.take(step, &turn, &mut placed, &mut ledger) {
                // One that cannot be done does not keep the others from it.
                Err(Trouble::Failed(why)) => synced.failed = synced.failed.or(Some(why)),
                done => done?,
            }
            if is_news {
                self.kept.save(&ledger)?;
            }
        }
        let marked = self.mark(&turn, &placed.there, &mut ledger, is_over);
        self.kept.save(&ledger)?;
        synced.failed = synced.failed.or(marked?);
        Ok(synced)
    }

    /// Hides the notes that became private in Drive after they were renamed
    /// here, which are known by what is in them.
    fn find_renamed(
        &self,
        scope: &Scope,
        here: &Here,
        known: &There,
        marked: &BTreeSet<String>,
        ledger: &Ledger,
        tell: &dyn Fn(Shift),
    ) {
        for (path, (id, item)) in known {
            let is_news = marked.contains(id) && !was_private(ledger, path, id);
            if is_news && here.get(path) != Some(item) {
                for now in self.same(here, item) {
                    tell(Shift::Private(scope.folder.join(now)));
                }
            }
        }
    }

    /// Makes the same notes private on both sides (FR-82), and gives why one
    /// could not be. As each is private or not, only one side can have changed
    /// since the last time, or both did the same.
    fn mark(
        &self,
        turn: &Turn,
        there: &There,
        ledger: &mut Ledger,
        is_over: &dyn Fn() -> bool,
    ) -> Result<Option<String>, Trouble> {
        let mut failed = None;
        for (path, known) in &mut ledger.items {
            let place = turn.scope.folder.join(path);
            let ours = turn.private.borrow().contains(&place);
            let theirs = turn.marked.borrow().contains(&known.id);
            let is_there = there.get(path).is_some_and(|(id, _)| *id == known.id);
            if (ours == known.private && theirs == ours) || !is_there || !self.store.exists(&place)
            {
                continue;
            }
            if ours == known.private {
                if theirs {
                    (turn.tell)(Shift::Private(place));
                } else if turn.scope.open.contains(path) {
                    // It would show at once: this waits for its tab to close.
                    continue;
                } else {
                    (turn.tell)(Shift::Public(place));
                }
                known.private = theirs;
                continue;
            }
            if ours != theirs {
                if is_over() {
                    break;
                }
                match self.drive.mark(&known.id, ours) {
                    Err(Trouble::Failed(why)) => {
                        failed.get_or_insert(why);
                        continue;
                    }
                    done => done?,
                }
            }
            known.private = ours;
        }
        Ok(failed)
    }

    /// The notes that are `here` with what `item` has. Empty ones are not the
    /// same for that.
    fn same<'h>(&self, here: &'h Here, item: &Item) -> Vec<&'h String> {
        if *item == Item::Folder || *item == Item::File((self.sum)(b"")) {
            return Vec::new();
        }
        let same = here.iter().filter(|it| it.1 == item);
        same.map(|it| it.0).collect()
    }

    /// Hides what is about to be at `path`, when it is private in Drive or was
    /// a private note that another took the place of: it is never here without
    /// that being known. Unless `is_new` here, one that was private on both
    /// sides stays as the user has it.
    fn hide(&self, turn: &Turn, path: &str, there: &There, ledger: &Ledger, is_new: bool) {
        let Some((id, item)) = there.get(path) else {
            return;
        };
        let is_news = is_new || !was_private(ledger, path, id);
        let folder = &turn.scope.folder;
        let is_from = |from: &String| {
            let is_there = turn.there.get(from).is_some_and(|it| it.1 == *item);
            !is_there && turn.scope.private.contains(&folder.join(from))
        };
        if (is_news && turn.marked.borrow().contains(id))
            || self.same(turn.here, item).into_iter().any(is_from)
        {
            (turn.tell)(Shift::Private(folder.join(path)));
        }
    }

    /// What moved here from `from` to `to`, maybe by another program, goes on
    /// private.
    fn follow(&self, turn: &Turn, from: &str, to: &str) {
        let folder = &turn.scope.folder;
        let (from, to) = (folder.join(from), folder.join(to));
        let private = turn.private.borrow().clone();
        for old in private {
            let Ok(way) = old.strip_prefix(&from) else {
                continue;
            };
            // Joined to nothing, a path would end in a slash.
            let new = to.components().chain(way.components()).collect();
            // With one there, it was not that which moved.
            if !self.store.exists(&old) {
                (turn.tell)(Shift::Follows {
                    from: old.clone(),
                    to: new,
                });
                (turn.tell)(Shift::Gone(old));
            }
        }
    }

    /// What both sides had the last time, for what it still says something of.
    fn remembered(
        &self,
        scope: &Scope,
        root: String,
        here: &Here,
        disks: BTreeSet<String>,
    ) -> Ledger {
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
                ..Ledger::default()
            };
        }
        // Nor does it say anything of a folder whose disk is not there now.
        for gone in ledger.disks.difference(&disks) {
            ledger.items.retain(|path, _| !is_in(path, gone));
        }
        ledger.disks = disks;
        ledger
    }

    /// What is in the notes folder. A link is left out, whatever it leads to:
    /// that is not in the folder.
    fn scan(&self, root: &Path) -> Result<Scanned, Trouble> {
        let mut scanned = Scanned::default();
        let mut folders = vec![String::new()];
        let real = self.store.real(root);
        while let Some(folder) = folders.pop() {
            let at = root.join(&folder);
            let inside = match self.store.list(&at) {
                Err(error) if !folder.is_empty() => {
                    scanned.leave(folder, &error);
                    continue;
                }
                inside => inside?,
            };
            for listed in inside {
                let path = if folder.is_empty() {
                    listed.name
                } else {
                    format!("{folder}/{}", listed.name)
                };
                let place = root.join(&path);
                if !is_synced(&path, listed.folder)
                    || self.store.real(&real.join(&path)) != real.join(&path)
                {
                    continue;
                }
                let item = if listed.folder {
                    if self.store.disk(&place) != self.store.disk(&at) {
                        scanned.disks.insert(path.clone());
                    }
                    folders.push(path.clone());
                    Item::Folder
                } else {
                    match self.store.read(&place) {
                        Ok(bytes) => Item::File((self.sum)(&bytes)),
                        Err(error) => {
                            scanned.leave(path, &error);
                            continue;
                        }
                    }
                };
                scanned.here.insert(path, item);
            }
        }
        Ok(scanned)
    }

    /// Does what makes the files of Drive have one path each.
    fn fix(&self, fix: Fix) -> Result<(), Trouble> {
        match fix {
            Fix::Place { id, name, from, to } => self.drive.move_to(&id, &name, &from, &to),
            // One that changed since is no more the same as the other.
            Fix::Drop(id, item) if self.drive.look(&id)?.as_ref() == Some(&item) => {
                self.drive.trash(&id, &item)
            }
            Fix::Drop(..) => Ok(()),
        }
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
        turn: &Turn,
        placed: &mut Placed,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let Turn {
            scope, here, tell, ..
        } = *turn;
        let there = &mut placed.there;
        match step {
            Step::Learn(path) => {
                if let Some((id, item)) = there.get(&path) {
                    learn(ledger, path, id.clone(), item);
                }
            }
            Step::Forget(path) => {
                ledger.items.remove(&path);
            }
            Step::Send(path) => self.send(path, turn, there, ledger)?,
            Step::MoveThere(from, to) => {
                self.follow(turn, &from, &to);
                self.move_there(&from, &to, placed, ledger)?;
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
                    self.drive.trash(&id, &item)?;
                    for twin in placed.twins.remove(&path).unwrap_or_default() {
                        self.drive.trash(&twin, &Item::Folder)?;
                    }
                }
                there.remove(&path);
                ledger.items.remove(&path);
            }
            Step::Fetch(path) => self.bring(path, turn, there, ledger)?,
            Step::Clash(path) => {
                // Before anything is moved, so that the note is never missing.
                let bytes = self.download(&path, there)?;
                self.hide(turn, &path, there, ledger, false);
                let place = scope.folder.join(&path);
                let beside = self.copy_of(scope, &path);
                let copy = scope.folder.join(&beside);
                tell(Shift::Follows {
                    from: place.clone(),
                    to: copy.clone(),
                });
                self.store.rename(&place, &copy)?;
                // What was here may be another note, no matter if private.
                self.hide(turn, &path, there, ledger, true);
                self.put(path, &bytes, scope, there, ledger)?;
                // At once: where the note was deleted for having moved to this
                // path, it is still known by what is in the copy.
                self.send(beside, turn, there, ledger)?;
            }
            Step::MoveHere(from, to) => {
                let is_free = self.is_inside(scope, &to) && self.now(scope, &to)?.is_none();
                if is_free && self.now(scope, &from)? == here.get(&from).cloned() {
                    let place = scope.folder.join(&to);
                    if let Some(folder) = place.parent() {
                        self.store.create_folder(folder)?;
                    }
                    // Both sides have them now. Unknown, one renamed here before
                    // the next sync would come back as new in Drive.
                    for (way, _) in to.match_indices('/') {
                        if let Some((id, item)) = there.get(&to[..way]) {
                            learn(ledger, to[..way].to_owned(), id.clone(), item);
                        }
                    }
                    let old = scope.folder.join(&from);
                    // It may have moved here too, since both had it.
                    tell(Shift::Follows {
                        from: old.clone(),
                        to: place.clone(),
                    });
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
                            || placed.twins.values().flatten().any(|id| *id == known.id)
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

    /// Moves in Drive what is at `from` to `to`, with all that is in it.
    fn move_there(
        &self,
        from: &str,
        to: &str,
        placed: &mut Placed,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let there = &mut placed.there;
        let Some((id, _)) = there.get(from).cloned() else {
            return Ok(());
        };
        let (old, _) = self.folder_there(from, there, ledger)?;
        let (new, name) = self.folder_there(to, there, ledger)?;
        self.drive.move_to(&id, &name, &old, &new)?;
        // What both had stays as it was: what changed in Drive is still to come.
        carry(there, from, to);
        carry(&mut ledger.items, from, to);
        let twins = placed.twins.remove(from).unwrap_or_default();
        carry(&mut placed.twins, from, to);
        for twin in twins {
            self.drive.trash(&twin, &Item::Folder)?;
        }
        Ok(())
    }

    /// Has at `path` what Drive has there, unless what is here changed
    /// meanwhile.
    fn bring(
        &self,
        path: String,
        turn: &Turn,
        there: &There,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let scope = turn.scope;
        let bytes = self.download(&path, there)?;
        let now = self.now(scope, &path)?;
        if !self.is_inside(scope, &path) || now != turn.here.get(&path).cloned() {
            return Ok(());
        }
        let place = scope.folder.join(&path);
        let is_there = |id: &str| there.values().any(|(it, _)| it == id);
        let known = ledger.items.get(&path);
        if now.is_none() {
            // It may be one of those that go, renamed and changed.
            for (from, _) in turn.going.iter().filter(|it| is_like(&it.1, &bytes)) {
                (turn.tell)(Shift::Follows {
                    from: from.clone(),
                    to: place.clone(),
                });
            }
        } else if matches!(now, Some(Item::File(_))) && known.is_some_and(|it| !is_there(&it.id)) {
            // Another took the path of this one, which was deleted.
            self.store.trash(&place)?;
        }
        self.hide(turn, &path, there, ledger, now.is_none());
        self.put(path, &bytes, scope, there, ledger)
    }

    /// Sends what is at `path` now.
    fn send(
        &self,
        path: String,
        turn: &Turn,
        there: &mut There,
        ledger: &mut Ledger,
    ) -> Result<(), Trouble> {
        let scope = turn.scope;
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
        let Some((id, before)) = there.get(&path).cloned() else {
            let private = turn.private.borrow().contains(&place);
            let Some(id) = self.drive.create(&name, &parent, &bytes, private)? else {
                // Its folder was deleted right before: the next time makes both.
                return Ok(());
            };
            if private {
                turn.marked.borrow_mut().insert(id.clone());
            }
            there.insert(path.clone(), (id.clone(), item.clone()));
            learn(ledger, path, id, &item);
            return Ok(());
        };
        // It changed in Drive meanwhile: the next time sees it.
        if self.drive.look(&id)?.as_ref() != Some(&before) {
            return Ok(());
        }
        let Some(ours) = self.drive.update(&id, &name, &bytes)? else {
            // It was deleted right before: the next time makes it again.
            return Ok(());
        };
        there.insert(path.clone(), (id.clone(), item.clone()));
        learn(ledger, path.clone(), id.clone(), &item);
        // Another computer may have sent its own between the two.
        if let Some(bytes) = self.drive.lost(&id, &ours, &before)? {
            let copy = scope.folder.join(self.copy_of(scope, &path));
            (turn.tell)(Shift::Follows {
                from: place,
                to: copy.clone(),
            });
            // It may have become private along with that.
            if self.drive.is_private(&id)? {
                (turn.tell)(Shift::Private(copy.clone()));
            }
            self.store.write(&copy, &bytes)?;
        }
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
        let (id, sum) = match there.get(path) {
            Some((id, Item::File(sum))) => (id, sum),
            Some((_, Item::Folder)) => return Ok(Vec::new()),
            // The folder it is in could not be moved there.
            None => return Err(Trouble::Failed(path.to_owned())),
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

impl Scanned {
    /// Leaves out what is at `path`, which could not be read.
    fn leave(&mut self, path: String, error: &io::Error) {
        let why = format!("{path}: {error}");
        self.failed.get_or_insert(why);
        self.unread.push(path);
    }
}

fn learn(ledger: &mut Ledger, path: String, id: String, item: &Item) {
    let sum = match item {
        Item::File(sum) => Some(sum.clone()),
        Item::Folder => None,
    };
    let private = was_private(ledger, &path, &id);
    ledger.items.insert(path, Known { id, sum, private });
}

/// Whether what is at `path`, with this ID in Drive, was private on both sides.
fn was_private(ledger: &Ledger, path: &str, id: &str) -> bool {
    let known = ledger.items.get(path);
    known.is_some_and(|known| known.id == id && known.private)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::application::cloud::Secret;
    use crate::application::test_drive::{FakeDrive, Stored, error, sum};
    use crate::application::test_support::{Kept, Memory};

    /// A computer with notes in `/n`.
    struct Computer {
        /// Left behind, so that something can change it in the middle of a sync.
        disk: &'static Memory,
        kept: Kept<Ledger>,
        open: BTreeSet<String>,
        private: RefCell<BTreeSet<PathBuf>>,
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
                private: RefCell::default(),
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
                private: self.private.borrow().clone(),
                seen: 0,
            }
        }

        /// Makes a note private, or no longer so.
        fn lock(&self, path: &str, private: bool) {
            let place = Path::new("/n").join(path);
            if private {
                self.private.borrow_mut().insert(place);
            } else {
                self.private.borrow_mut().remove(&place);
            }
        }

        /// The notes that are private and are here.
        fn locks(&self) -> Vec<String> {
            let private = self.private.borrow();
            let here = private.iter().filter(|it| self.disk.exists(it));
            here.map(|it| it.strip_prefix("/n").unwrap().display().to_string())
                .collect()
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
                shift.apply(&mut self.private.borrow_mut());
                let shift = match shift {
                    Shift::Follows { from, to } => format!("{}>{}", way(&from), way(&to)),
                    Shift::Gone(from) => format!("{}>", way(&from)),
                    Shift::Private(place) => format!("+{}", way(&place)),
                    Shift::Public(place) => format!("-{}", way(&place)),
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
    fn a_folder_renamed_in_drive_and_right_after_here_is_one() {
        let drive = FakeDrive::default();
        let one = Computer::with(&["A/", "A/B/", "A/B/C/", "A/B/C/c.md=1", "A/a.md=2"]);
        one.settle(&drive);
        drive.change("A", |it| it.name = "There".to_owned());
        // Only once: nothing comes between the two.
        assert_eq!(one.sync(&drive), Ok(Synced::default()));
        let (from, to) = (Path::new("/n/There"), Path::new("/n/Here"));
        (&one.disk).rename(from, to).unwrap();
        one.settle(&drive);
        let expected = [
            "Here/",
            "Here/B/",
            "Here/B/C/",
            "Here/B/C/c.md=1",
            "Here/a.md=2",
        ];
        assert_eq!(one.tree(), expected);
        assert_eq!(drive.tree(), expected);
    }

    #[test]
    fn a_folder_that_moves_here_moves_in_drive_at_once() {
        let (one, two, drive) = two();
        one.put("A/B/");
        one.put("A/B/c.md=3");
        one.settle(&drive);
        two.settle(&drive);
        // What Notebook does not sync goes with it.
        let folder = drive
            .files
            .borrow()
            .iter()
            .find(|it| it.name == "A")
            .unwrap()
            .id
            .clone();
        drive.files.borrow_mut().push(Stored {
            id: "pdf".to_owned(),
            name: "x.pdf".to_owned(),
            parent: folder.clone(),
            ..Stored::default()
        });
        let rename = |from: &str, to: &str| {
            let place = |path: &str| Path::new("/n").join(path);
            (&one.disk).rename(&place(from), &place(to)).unwrap();
        };
        rename("A", "Z");
        rename("Z/B", "Z/Y");
        // Changed there meanwhile.
        two.put("A/b.md=new");
        two.settle(&drive);
        drive.asked.borrow_mut().clear();
        one.settle(&drive);
        assert_eq!(drive.trashed(), [""; 0]);
        let expected = [
            ".images/",
            ".images/x.png=i",
            "Z/",
            "Z/Y/",
            "Z/Y/c.md=3",
            "Z/b.md=new",
            "a.md=1",
        ];
        assert_eq!(one.tree(), expected);
        let files = drive.files.borrow();
        assert_eq!(files.iter().find(|it| it.name == "Z").unwrap().id, folder);
        drop(files);
        two.settle(&drive);
        assert_eq!(two.tree(), expected);
        // Into a folder that is new too.
        one.put("N/");
        rename("Z", "N/Z");
        one.settle(&drive);
        two.settle(&drive);
        assert_eq!(drive.trashed(), [""; 0]);
        assert_eq!(two.tree(), one.tree());
        assert!(one.tree().contains(&"N/Z/Y/c.md=3".to_owned()));
    }

    #[test]
    fn a_folder_renamed_is_one_request() {
        let (one, _, drive) = two();
        drive.asked.borrow_mut().clear();
        let (from, to) = (Path::new("/n/A"), Path::new("/n/Z"));
        (&one.disk).rename(from, to).unwrap();
        assert_eq!(one.sync(&drive), Ok(Synced::default()));
        let asked = drive.asked.borrow();
        let changes = asked.iter().filter(|it| !it.starts_with("Get"));
        assert_eq!(changes.count(), 1, "{asked:?}");
    }

    #[test]
    fn a_folder_that_is_twice_in_drive_moves_as_one() {
        let (one, two, drive) = two();
        let files = drive.files.borrow().clone();
        let folder = files.iter().find(|it| it.name == "A").unwrap();
        // It has a folder that is twice there too.
        for (id, name, parent) in [
            ("x1", "A", &*folder.parent),
            ("x2", "B", &*folder.id),
            ("x3", "B", &*folder.id),
        ] {
            drive.files.borrow_mut().push(Stored {
                id: id.to_owned(),
                name: name.to_owned(),
                parent: parent.to_owned(),
                ..folder.clone()
            });
        }
        one.settle(&drive);
        let (from, to) = (Path::new("/n/A"), Path::new("/n/Z"));
        (&one.disk).rename(from, to).unwrap();
        // The folder inside is gone, in both.
        (&one.disk).trash(Path::new("/n/Z/B")).unwrap();
        one.settle(&drive);
        two.settle(&drive);
        let expected = [".images/", ".images/x.png=i", "Z/", "Z/b.md=2", "a.md=1"];
        assert_eq!(one.tree(), expected);
        assert_eq!(two.tree(), expected);
        assert_eq!(drive.tree(), expected);
    }

    #[test]
    fn a_folder_that_goes_into_another_that_was_renamed_goes_after_it() {
        let (one, two, drive) = two();
        one.put("B/b.md=4");
        one.settle(&drive);
        two.settle(&drive);
        for (from, to) in [("/n/B", "/n/D"), ("/n/A", "/n/D/C")] {
            (&one.disk).rename(Path::new(from), Path::new(to)).unwrap();
        }
        one.settle(&drive);
        two.settle(&drive);
        assert_eq!(drive.trashed(), [""; 0]);
        let expected = [
            ".images/",
            ".images/x.png=i",
            "D/",
            "D/C/",
            "D/C/b.md=2",
            "D/b.md=4",
            "a.md=1",
        ];
        assert_eq!(drive.tree(), expected);
        assert_eq!(two.tree(), expected);
    }

    #[test]
    fn a_folder_that_became_one_with_another_goes_from_where_it_was() {
        let (one, _, drive) = two();
        let files = drive.files.borrow().clone();
        let folder = files.iter().find(|it| it.name == "A").unwrap();
        // Its ID comes before, so that of the one here is the other.
        drive.files.borrow_mut().push(Stored {
            id: "a".to_owned(),
            name: "Z".to_owned(),
            ..folder.clone()
        });
        drive.change("A", |it| it.name = "Z".to_owned());
        one.settle(&drive);
        let expected = [".images/", ".images/x.png=i", "Z/", "Z/b.md=2", "a.md=1"];
        assert_eq!(one.tree(), expected);
    }

    #[test]
    fn a_folder_that_cannot_be_moved_in_drive_loses_nothing() {
        let (one, two, drive) = two();
        // What does not change says that it is the same folder.
        one.put("A/c.md=3");
        one.settle(&drive);
        two.settle(&drive);
        two.put("A/b.md=theirs");
        two.settle(&drive);
        let (from, to) = (Path::new("/n/A"), Path::new("/n/Z"));
        (&one.disk).rename(from, to).unwrap();
        one.put("Z/b.md=ours");
        *drive.refuses.borrow_mut() = Some((1, Ok(error(403, "forbidden"))));
        *drive.once.borrow_mut() = true;
        let synced = one.sync(&drive).unwrap();
        assert_eq!(synced.failed.as_deref(), Some("HTTP 403 forbidden"));
        assert!(one.tree().contains(&"Z/b.md=ours".to_owned()));
        for _ in 0..3 {
            one.sync(&drive).unwrap();
            two.sync(&drive).unwrap();
        }
        assert_eq!(one.tree(), two.tree());
        for text in ["=ours", "=theirs"] {
            assert!(one.tree().iter().any(|it| it.ends_with(text)), "{text}");
        }
    }

    #[test]
    fn what_changed_in_drive_in_what_moved_here_still_comes_when_it_stops() {
        for steps in 0..4 {
            let (one, two, drive) = two();
            two.put("a.md=new");
            two.settle(&drive);
            let (from, to) = (Path::new("/n/a.md"), Path::new("/n/z.md"));
            (&one.disk).rename(from, to).unwrap();
            one.steps.set(steps);
            one.sync(&drive).unwrap();
            one.steps.set(usize::MAX);
            one.settle(&drive);
            assert!(one.tree().contains(&"z.md=new".to_owned()), "{steps}");
        }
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
        assert!(one.sync(&drive).unwrap().failed.is_some());
        assert_eq!(drive.trashed(), [""; 0]);
        one.disk.refuse(false);
        // With nothing to go by, there is nothing to do.
        one.disk.unread.borrow_mut().insert("/n".into());
        assert!(matches!(one.sync(&drive), Err(Trouble::Failed(_))));
        one.disk.unread.borrow_mut().clear();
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
        assert_eq!(shifts(&two, &drive), ["a.md>z.md", "a.md>z.md", "a.md>"]);
        // Said before it is there, and after it is not where it was.
        let has = |tree: &[String], path: &str| tree.iter().any(|it| it.starts_with(path));
        let told = two.shifts.borrow().clone();
        assert!(!has(&told[0].1, "z.md") && has(&told[0].1, "a.md"));
        assert!(has(&told[2].1, "z.md") && !has(&told[2].1, "a.md"));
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
    fn a_note_moved_there_from_a_folder_renamed_here_is_told_as_the_same() {
        let (one, two, drive) = two();
        one.put("A/c.md=3");
        one.settle(&drive);
        two.settle(&drive);
        let rename = |computer: &Computer, from: &str, to: &str| {
            (&computer.disk)
                .rename(Path::new(from), Path::new(to))
                .unwrap();
        };
        rename(&one, "/n/A/b.md", "/n/b.md");
        one.settle(&drive);
        rename(&two, "/n/A", "/n/Z");
        let told = shifts(&two, &drive);
        assert!(told.contains(&"Z/b.md>b.md".to_owned()), "{told:?}");
        assert!(two.tree().contains(&"b.md=2".to_owned()));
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

    /// Has `note` on this computer, which goes to Drive while the other is in
    /// the middle of a sync, right before its first request with `asked`.
    fn at_once(computer: Computer, note: &'static str, drive: &FakeDrive, asked: &str) {
        meanwhile(drive, asked, move |drive| {
            computer.put(note);
            computer.sync(drive).unwrap();
        });
    }

    /// Syncs each of `computers` until nothing is left to do, and checks that
    /// all have the same.
    fn settled(computers: &[&Computer], drive: &FakeDrive) -> Vec<String> {
        for _ in 0..3 {
            for computer in computers {
                assert_eq!(computer.sync(drive).unwrap().failed, None);
            }
        }
        for computer in computers {
            computer.settle(drive);
            assert_eq!(computer.tree(), drive.tree());
        }
        drive.tree()
    }

    #[test]
    fn two_notes_made_with_the_same_name_at_once_both_stay() {
        let (one, two, drive) = two();
        let last = Computer::with(&[]);
        last.settle(&drive);
        one.put("New.md=from one");
        at_once(two, "New.md=from two", &drive, "Post");
        one.sync(&drive).unwrap();
        let tree = settled(&[&one, &last], &drive);
        for note in ["New.md=from two", "New 2.md=from one"] {
            assert!(tree.contains(&note.to_owned()), "{tree:?}");
        }
        assert_eq!(drive.trashed(), [""; 0]);
    }

    #[test]
    fn the_same_note_made_at_once_is_one() {
        let (one, two, drive) = two();
        one.put("New.md=same");
        at_once(two, "New.md=same", &drive, "Post");
        one.sync(&drive).unwrap();
        settled(&[&one], &drive);
        assert_eq!(drive.trashed(), ["New.md"]);
        assert!(one.tree().contains(&"New.md=same".to_owned()));
        // But not when it changed since they were listed.
        let (one, two, drive) = self::two();
        one.put("New.md=same");
        at_once(two, "New.md=same", &drive, "Post");
        one.sync(&drive).unwrap();
        meanwhile(&drive, "fields=trashed", |drive| {
            let mut files = drive.files.borrow_mut();
            files.last_mut().unwrap().bytes = b"changed".to_vec();
        });
        one.sync(&drive).unwrap();
        let tree = settled(&[&one], &drive);
        assert!(tree.contains(&"New 2.md=changed".to_owned()), "{tree:?}");
    }

    #[test]
    fn a_note_renamed_in_drive_to_the_name_of_another_writes_over_neither() {
        for (from, to) in [("a.md", "b.md"), ("b.md", "a.md")] {
            let one = Computer::with(&["a.md=text A", "b.md=text B"]);
            let drive = FakeDrive::default();
            one.settle(&drive);
            drive.change(from, |it| to.clone_into(&mut it.name));
            let tree = settled(&[&one], &drive);
            let texts: BTreeSet<&str> = tree
                .iter()
                .map(|it| it.split_once('=').unwrap().1)
                .collect();
            assert_eq!(texts, ["text A", "text B"].into());
            assert_eq!(tree.len(), 2);
        }
    }

    #[test]
    fn folders_made_with_the_same_name_at_once_become_one() {
        let (one, two, drive) = two();
        one.put("W/1.md=one");
        at_once(two, "W/2.md=two", &drive, "Post");
        one.sync(&drive).unwrap();
        for _ in 0..3 {
            one.sync(&drive).unwrap();
        }
        let has = |tree: &[String], note: &str| tree.contains(&note.to_owned());
        assert!(has(&one.tree(), "W/1.md=one") && has(&one.tree(), "W/2.md=two"));
        let last = Computer::with(&[]);
        last.settle(&drive);
        assert_eq!(last.tree(), one.tree());
        // Deleted, both go.
        for note in ["/n/W/1.md", "/n/W/2.md", "/n/W"] {
            (&one.disk).trash(Path::new(note)).unwrap();
        }
        one.settle(&drive);
        assert_eq!(drive.tree(), NOTES);
        last.settle(&drive);
        assert_eq!(last.tree(), NOTES);
    }

    #[test]
    fn it_stops_while_it_gives_names() {
        let one = Computer::with(&["a.md=1", "b.md=2"]);
        let drive = FakeDrive::default();
        one.settle(&drive);
        drive.change("b.md", |it| "a.md".clone_into(&mut it.name));
        one.steps.set(0);
        assert_eq!(one.sync(&drive), Ok(Synced::default()));
        assert_eq!(drive.tree(), ["a.md=1", "a.md=2"]);
        assert_eq!(one.tree(), ["a.md=1", "b.md=2"]);
        one.steps.set(usize::MAX);
        // One that Drive does not take is said.
        *drive.refuses.borrow_mut() = Some((1, Ok(error(400, "badName"))));
        *drive.once.borrow_mut() = true;
        let failed = Some("HTTP 400 badName".to_owned());
        assert_eq!(one.sync(&drive).unwrap().failed, failed);
        assert_eq!(settled(&[&one], &drive).len(), 2);
    }

    #[test]
    fn a_folder_deleted_here_goes_with_what_notebook_does_not_sync() {
        let (one, _, drive) = two();
        let folder = drive
            .files
            .borrow()
            .iter()
            .find(|it| it.name == "A")
            .unwrap()
            .id
            .clone();
        drive.files.borrow_mut().push(Stored {
            id: "id900".to_owned(),
            name: "contract.pdf".to_owned(),
            parent: folder,
            ..Default::default()
        });
        (&one.disk).trash(Path::new("/n/A")).unwrap();
        one.settle(&drive);
        assert_eq!(drive.trashed(), ["A", "b.md", "contract.pdf"]);
    }

    #[test]
    fn a_note_sent_by_two_at_once_keeps_both() {
        let (one, two, drive) = two();
        one.put("a.md=from one");
        at_once(two, "a.md=from two", &drive, "Patch");
        assert_eq!(shifts(&one, &drive), ["a.md>a (pc, 2026-12-28).md"]);
        let tree = settled(&[&one], &drive);
        for note in ["a.md=from one", "a (pc, 2026-12-28).md=from two"] {
            assert!(tree.contains(&note.to_owned()), "{tree:?}");
        }
    }

    #[test]
    fn a_private_note_sent_by_two_at_once_has_a_private_copy() {
        let (one, two, drive) = two();
        one.put("a.md=from one");
        two.lock("a.md", true);
        at_once(two, "a.md=from two", &drive, "Patch");
        assert_eq!(
            shifts(&one, &drive),
            ["a.md>a (pc, 2026-12-28).md", "+a (pc, 2026-12-28).md"]
        );
        one.sync(&drive).unwrap();
        assert_eq!(one.locks(), ["a (pc, 2026-12-28).md", "a.md"]);
    }

    #[test]
    fn the_ledger_says_only_of_the_private_that_they_are() {
        let known = |private| Known {
            id: "x".to_owned(),
            sum: None,
            private,
        };
        assert_eq!(toml::to_string(&known(false)).unwrap(), "id = \"x\"\n");
        let text = toml::to_string(&known(true)).unwrap();
        assert_eq!(text, "id = \"x\"\nprivate = true\n");
        // One of before the marks says of no note that it is.
        assert_eq!(toml::from_str::<Known>("id = \"x\"").unwrap(), known(false));
    }

    #[test]
    fn a_note_changed_right_as_it_is_deleted_comes_back() {
        let (one, two, drive) = two();
        one.disk.remove("/n/a.md");
        at_once(two, "a.md=from two", &drive, "Patch");
        one.sync(&drive).unwrap();
        assert_eq!(drive.trashed(), [""; 0]);
        let tree = settled(&[&one], &drive);
        assert!(tree.contains(&"a.md=from two".to_owned()), "{tree:?}");
    }

    #[test]
    fn a_note_deleted_right_as_it_is_sent_is_made_again() {
        let (one, two, drive) = two();
        one.put("a.md=mine");
        meanwhile(&drive, "Patch", move |drive| {
            two.disk.remove("/n/a.md");
            two.sync(drive).unwrap();
        });
        one.sync(&drive).unwrap();
        let tree = settled(&[&one], &drive);
        assert!(tree.contains(&"a.md=mine".to_owned()), "{tree:?}");
    }

    #[test]
    fn a_new_note_whose_folder_is_deleted_right_as_it_is_sent_is_made_again() {
        let (one, two, drive) = two();
        one.put("A/new.md=3");
        meanwhile(&drive, "uploadType=multipart", |drive| {
            drive.change("A", |it| it.trashed = true);
            drive.change("b.md", |it| it.trashed = true);
        });
        one.sync(&drive).unwrap();
        one.sync(&drive).unwrap();
        one.settle(&drive);
        two.settle(&drive);
        let expected = [".images/", ".images/x.png=i", "A/", "A/new.md=3", "a.md=1"];
        assert_eq!(one.tree(), expected);
        assert_eq!(two.tree(), expected);
    }

    #[test]
    fn a_note_made_again_in_drive_takes_the_place_of_the_one_deleted() {
        let (one, two, drive) = two();
        one.disk.remove("/n/a.md");
        one.settle(&drive);
        one.put("a.md=another");
        one.settle(&drive);
        two.settle(&drive);
        assert_eq!(two.tree(), one.tree());
        assert_eq!(two.disk.trashed(), ["/n/a.md"]);
        // One that only changed is no other.
        one.put("a.md=changed");
        one.settle(&drive);
        two.settle(&drive);
        assert_eq!(two.tree(), one.tree());
        assert_eq!(two.disk.trashed(), ["/n/a.md"]);
    }

    #[test]
    fn what_cannot_be_read_here_is_left_as_it_is_in_drive() {
        for (unread, left) in [("/n/A", "A"), ("/n/a.md", "a.md"), ("/n/A/b.md", "A/b.md")] {
            let (one, two, drive) = two();
            one.disk.unread.borrow_mut().insert(unread.into());
            one.put("c.md=new");
            two.put("A/d.md=new");
            two.put("a.md=changed");
            two.put("A/b.md=changed");
            two.settle(&drive);
            let before = one.disk.get(
                &unread
                    .replace("/n/A", "/n/A/b.md")
                    .replace("b.md/b.md", "b.md"),
            );
            let failed = one.sync(&drive).unwrap().failed.unwrap();
            assert_eq!(failed, format!("{left}: permission denied"));
            assert!(drive.tree().contains(&"c.md=new".to_owned()));
            assert_eq!(drive.trashed(), [""; 0]);
            let after = one.disk.get(
                &unread
                    .replace("/n/A", "/n/A/b.md")
                    .replace("b.md/b.md", "b.md"),
            );
            assert_eq!(after, before);
            // And comes once it can.
            one.disk.unread.borrow_mut().clear();
            settled(&[&one, &two], &drive);
        }
    }

    #[test]
    fn a_folder_whose_disk_is_not_there_is_not_taken_as_deleted() {
        let (one, two, drive) = two();
        one.disk.disks.borrow_mut().insert("/n/A".into());
        one.settle(&drive);
        // As the folder where it was is, with something in it or not.
        one.disk.disks.borrow_mut().clear();
        one.disk.remove("/n/A/b.md");
        one.put("A/c.md=new");
        one.disk.remove("/n/a.md");
        one.settle(&drive);
        assert_eq!(drive.trashed(), ["a.md"]);
        assert!(one.tree().contains(&"A/b.md=2".to_owned()));
        // From then on it is a folder like any other.
        one.disk.remove("/n/A/b.md");
        one.settle(&drive);
        assert_eq!(drive.trashed(), ["b.md", "a.md"]);
        settled(&[&two, &one], &drive);
    }

    #[test]
    fn a_note_renamed_and_changed_there_is_told_as_the_same() {
        let one = Computer::with(&["a.md=some words here", "b.md=else"]);
        let drive = FakeDrive::default();
        one.settle(&drive);
        let two = Computer::with(&[]);
        two.settle(&drive);
        one.disk.remove("/n/a.md");
        one.disk.remove("/n/b.md");
        one.put("z.md=some words there");
        one.put("y.md=nothing of it");
        one.settle(&drive);
        assert_eq!(shifts(&two, &drive), ["a.md>z.md", "b.md>", "a.md>"]);
        // Before it is there.
        assert!(
            !two.shifts.borrow()[0]
                .1
                .iter()
                .any(|it| it.starts_with("z.md"))
        );
    }

    /// The names of what is private in each computer and in Drive, once it has
    /// all gone to all.
    fn private(one: &Computer, two: &Computer, drive: &FakeDrive) -> [Vec<String>; 3] {
        for computer in [one, two, one] {
            assert_eq!(computer.sync(drive), Ok(Synced::default()));
        }
        one.settle(drive);
        two.settle(drive);
        let mut there = drive.private();
        there.sort();
        [one.locks(), two.locks(), there]
    }

    /// The same names on both computers and in Drive.
    fn all(names: &[&str]) -> [Vec<String>; 3] {
        let names: Vec<String> = names.iter().map(|&it| it.to_owned()).collect();
        [names.clone(), names.clone(), names]
    }

    #[test]
    fn a_note_private_on_one_computer_is_on_the_other_until_it_no_longer_is() {
        let (one, two, drive) = two();
        one.lock("a.md", true);
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        // Any of them may take it back.
        two.lock("a.md", false);
        assert_eq!(private(&one, &two, &drive), all(&[]));
        // Both at once agree.
        one.lock("a.md", true);
        two.lock("a.md", true);
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        // Changing it in between keeps it so.
        one.put("a.md=new");
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        assert_eq!(two.disk.get("/n/a.md").unwrap(), b"new");
    }

    #[test]
    fn a_new_private_note_is_never_there_without_its_lock() {
        let (one, two, drive) = two();
        one.put("c.md=3");
        one.lock("c.md", true);
        one.sync(&drive).unwrap();
        let asked = drive.asked.borrow().clone();
        assert!(!asked.iter().any(|it| it.starts_with("Patch")), "{asked:?}");
        assert_eq!(drive.private(), ["c.md"]);
        two.shifts.borrow_mut().clear();
        two.sync(&drive).unwrap();
        // It is told before the note is here.
        let shifts = two.shifts.take();
        assert_eq!(shifts.len(), 1);
        assert_eq!(shifts[0].0, "+c.md");
        assert!(!shifts[0].1.contains(&"c.md=3".to_owned()));
    }

    #[test]
    fn a_private_note_that_changed_on_both_has_a_private_copy() {
        let (one, two, drive) = two();
        one.put("a.md=one");
        one.lock("a.md", true);
        one.sync(&drive).unwrap();
        two.put("a.md=two");
        two.sync(&drive).unwrap();
        assert_eq!(two.locks(), ["a (pc, 2026-12-28).md", "a.md"]);
        // One made in its place where it was deleted is another, and is not.
        let (one, two, drive) = two_private();
        one.put("a.md=changed");
        one.sync(&drive).unwrap();
        two.lock("a.md", false);
        two.put("a.md=another");
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        assert_eq!(one.disk.get("/n/a.md").unwrap(), b"changed");
    }

    #[test]
    fn computers_that_meet_take_a_note_as_private_when_one_does() {
        for first in [true, false] {
            let drive = FakeDrive::default();
            let (one, two) = (Computer::with(&["a.md=1"]), Computer::with(&["a.md=1"]));
            if first { &one } else { &two }.lock("a.md", true);
            assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        }
        // Sent at once, one of the two files stays.
        for first in [true, false] {
            let drive = FakeDrive::default();
            let one = Computer::with(&["a.md=1"]);
            one.sync(&drive).unwrap();
            let two = Computer::with(&[]);
            two.sync(&drive).unwrap();
            for computer in [&one, &two] {
                computer.put("b.md=2");
            }
            if first { &one } else { &two }.lock("b.md", true);
            one.sync(&drive).unwrap();
            at_once(two, "c.md=3", &drive, "Get");
            let third = Computer::with(&[]);
            third.sync(&drive).unwrap();
            if first {
                assert_eq!(third.locks(), ["b.md"]);
            }
        }
    }

    #[test]
    fn a_private_note_in_a_tab_hides_at_once_and_shows_only_once_closed() {
        let (one, mut two, drive) = two();
        two.open = ["a.md".to_owned()].into();
        one.lock("a.md", true);
        one.sync(&drive).unwrap();
        two.sync(&drive).unwrap();
        assert_eq!(two.locks(), ["a.md"]);
        one.lock("a.md", false);
        one.sync(&drive).unwrap();
        two.sync(&drive).unwrap();
        assert_eq!(two.locks(), ["a.md"]);
        assert_eq!(drive.private(), [""; 0]);
        two.open.clear();
        assert_eq!(private(&one, &two, &drive), all(&[]));
    }

    #[test]
    fn a_private_note_that_another_program_moves_goes_on_private() {
        for (from, to, note, moved) in [
            ("a.md", "b.md", "a.md", "b.md"),
            ("A", "B", "A/b.md", "B/b.md"),
        ] {
            let (one, two, drive) = two();
            one.lock(note, true);
            private(&one, &two, &drive);
            let place = |path: &str| Path::new("/n").join(path);
            (&one.disk).rename(&place(from), &place(to)).unwrap();
            one.shifts.borrow_mut().clear();
            one.sync(&drive).unwrap();
            let shifts = one.shifts.take().into_iter().map(|it| it.0);
            let expected = [format!("{note}>{moved}"), format!("{note}>")];
            assert_eq!(shifts.collect::<Vec<_>>(), expected);
            assert_eq!(*one.private.borrow(), [place(moved)].into());
            two.sync(&drive).unwrap();
            assert_eq!(two.locks(), [moved]);
        }
        // Another in its place is not what moved.
        let (one, _, drive) = two();
        one.lock("b.md", true);
        one.put("b.md=1");
        one.put("a.md=2");
        one.lock("a.md", true);
        one.lock("b.md", false);
        one.sync(&drive).unwrap();
        assert_eq!(one.locks(), ["a.md"]);
    }

    #[test]
    fn a_name_that_another_note_leaves_keeps_the_lock_from_it() {
        let (one, two, drive) = two();
        one.put("c.md=3");
        one.lock("a.md", true);
        private(&one, &two, &drive);
        // In Drive, `c.md` goes to `d.md` and `a.md` takes its name.
        drive.change("c.md", |file| "d.md".clone_into(&mut file.name));
        drive.change("a.md", |file| "c.md".clone_into(&mut file.name));
        assert_eq!(private(&one, &two, &drive), all(&["c.md"]));
        assert_eq!(one.disk.get("/n/d.md").unwrap(), b"3");
    }

    #[test]
    fn a_note_renamed_on_both_before_one_knew_it_is_private_hides_on_both() {
        let (one, two, drive) = two();
        one.lock("a.md", true);
        let rename = |computer: &Computer, to: &str| {
            let to = Path::new("/n").join(to);
            (&computer.disk).rename(Path::new("/n/a.md"), &to).unwrap();
        };
        rename(&one, "b.md");
        rename(&two, "c.md");
        two.put("A/other.md=other");
        one.sync(&drive).unwrap();
        assert_eq!(private(&one, &two, &drive), all(&["b.md", "c.md"]));
        // Also when the one that knows comes last.
        let (one, two, drive) = self::two();
        rename(&two, "c.md");
        two.sync(&drive).unwrap();
        rename(&one, "b.md");
        one.lock("b.md", true);
        assert_eq!(private(&one, &two, &drive), all(&["b.md", "c.md"]));
        // Also when that one put another in its place, and was the first.
        let (one, two, drive) = self::two();
        rename(&two, "b.md");
        two.put("a.md=another");
        two.sync(&drive).unwrap();
        one.lock("a.md", true);
        assert_eq!(private(&one, &two, &drive), all(&["a.md", "b.md"]));
        // An empty note is not the same as any other for that.
        let (one, two, drive) = self::two();
        one.put("a.md=");
        one.lock("a.md", true);
        two.put("b.md=");
        two.sync(&drive).unwrap();
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        // Also with another in its place.
        let (one, two, drive) = self::two();
        one.lock("a.md", true);
        rename(&two, "b.md");
        two.put("a.md=another");
        one.sync(&drive).unwrap();
        assert_eq!(private(&one, &two, &drive), all(&["a.md", "b.md"]));
        // One that is where it was gives its lock to no other like it.
        let (one, two, drive) = self::two();
        one.lock("a.md", true);
        two.put("c.md=1");
        one.sync(&drive).unwrap();
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
        // Nor does one that is no longer private here on purpose.
        rename(&two, "b.md");
        two.disk.remove("/n/c.md");
        two.private.borrow_mut().clear();
        assert_eq!(private(&one, &two, &drive), all(&[]));
    }

    #[test]
    fn a_mark_that_does_not_go_is_tried_again() {
        let (one, _, drive) = two();
        one.lock("a.md", true);
        one.lock("A/b.md", true);
        let refuse = |drive: &FakeDrive| {
            *drive.refuses.borrow_mut() = Some((0, Ok(error(400, "odd"))));
        };
        *drive.once.borrow_mut() = true;
        meanwhile(&drive, "Patch", refuse);
        // One that cannot go does not keep the other from it.
        let failed = one.sync(&drive).unwrap().failed;
        assert_eq!(failed, Some("HTTP 400 odd".to_owned()));
        assert_eq!(drive.private(), ["a.md"]);
        assert_eq!(one.sync(&drive), Ok(Synced::default()));
        assert_eq!(drive.private().len(), 2);
        // With no connection, nothing is taken as done.
        one.lock("a.md", false);
        *drive.once.borrow_mut() = false;
        meanwhile(&drive, "Patch", |drive| {
            *drive.refuses.borrow_mut() = Some((0, Err("gone".to_owned())));
        });
        let gone = Trouble::Offline("gone".to_owned());
        assert_eq!(one.sync(&drive), Err(gone));
        drive.refuses.borrow_mut().take();
        one.sync(&drive).unwrap();
        assert_eq!(drive.private(), ["b.md"]);
    }

    #[test]
    fn marking_stops_when_it_is_over() {
        let (one, _, drive) = two();
        one.lock("a.md", true);
        one.lock("A/b.md", true);
        one.steps.set(1);
        one.sync(&drive).unwrap();
        assert_eq!(drive.private(), ["b.md"]);
        one.steps.set(usize::MAX);
        one.sync(&drive).unwrap();
        assert_eq!(drive.private().len(), 2);
    }

    #[test]
    fn a_note_that_is_on_one_side_alone_changes_no_mark() {
        // Deleted in Drive, and still here in a tab.
        let (mut one, two, drive) = two();
        one.lock("a.md", true);
        private(&one, &two, &drive);
        one.open = ["a.md".to_owned()].into();
        drive.change("a.md", |file| file.trashed = true);
        one.sync(&drive).unwrap();
        one.open.clear();
        one.shifts.borrow_mut().clear();
        drive.change("b.md", |file| file.private = true);
        // Changed there right as it is deleted here: it comes back private.
        two.lock("a.md", true);
        assert_eq!(one.locks(), ["a.md"]);
        one.sync(&drive).unwrap();
        let shifts: Vec<String> = one.shifts.take().into_iter().map(|it| it.0).collect();
        assert_eq!(shifts, ["a.md>", "+A/b.md"]);
        let (one, two, drive) = two_private();
        one.disk.remove("/n/a.md");
        one.lock("a.md", false);
        meanwhile(&drive, "fields=trashed", |drive| {
            drive.change("a.md", |file| file.bytes = b"new".to_vec());
        });
        one.sync(&drive).unwrap();
        assert_eq!(drive.private(), ["a.md"]);
        assert_eq!(private(&one, &two, &drive), all(&["a.md"]));
    }

    /// Two computers with `a.md` private.
    fn two_private() -> (Computer, Computer, FakeDrive) {
        let (one, two, drive) = two();
        one.lock("a.md", true);
        private(&one, &two, &drive);
        (one, two, drive)
    }

    /// Things done at random on two computers, one syncing in the middle of the
    /// other too.
    struct History {
        // Left behind, so that one can sync in the middle of the other.
        one: &'static Computer,
        two: &'static Computer,
        drive: &'static FakeDrive,
        chance: u64,
        /// How many texts were written, which makes each unlike the others.
        written: usize,
        /// What was written and nobody who saw it wrote over or deleted.
        newest: BTreeSet<String>,
        /// What is in the notes that became private.
        secrets: BTreeSet<String>,
        /// Whether no one makes a note public again, nor renames it with
        /// another program, which leaves its lock behind.
        is_strict: bool,
    }

    impl History {
        fn of(seed: u64) -> Self {
            let (one, two, drive) = two();
            Self {
                one: Box::leak(Box::new(one)),
                two: Box::leak(Box::new(two)),
                drive: Box::leak(Box::new(drive)),
                chance: seed,
                written: 0,
                newest: BTreeSet::new(),
                secrets: BTreeSet::new(),
                is_strict: seed.is_multiple_of(2),
            }
        }

        fn next(&mut self, most: u64) -> u64 {
            self.chance = self
                .chance
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.chance >> 33) % most
        }

        fn pick<T: Copy>(&mut self, all: &[T]) -> T {
            let at = self.next(u64::try_from(all.len()).unwrap());
            all[usize::try_from(at).unwrap()]
        }

        fn path(&mut self) -> &'static str {
            self.pick(&["a.md", "A/b.md", "c.md", "B/d.md", "B/C/e.md", "A/a.md"])
        }

        /// Whether a lock goes with what is renamed, as in Notebook.
        fn in_notebook(&mut self) -> bool {
            self.is_strict || self.next(2) == 0
        }

        /// Does one thing on one of the computers.
        fn step(&mut self) {
            let computers = [self.one, self.two];
            let at = usize::try_from(self.next(2)).unwrap();
            let (computer, other) = (computers[at], computers[1 - at]);
            let path = self.path();
            match self.next(9) {
                0 | 1 => self.write(computer, path),
                2 => self.rename(computer, path),
                3 => {
                    if let Some(old) = text_at(computer, path) {
                        self.forget(&old);
                        computer.disk.remove(&format!("/n/{path}"));
                        computer.lock(path, false);
                    }
                }
                4 => {
                    // The other syncs too, in the middle of it.
                    let asked = ["Post", "Patch", "alt=media", "fields=trashed", "Get"];
                    let asked = self.pick(&asked);
                    if self.next(3) == 0 {
                        meanwhile(self.drive, asked, move |drive| {
                            other.sync(drive).unwrap();
                        });
                    }
                    computer.sync(self.drive).unwrap();
                    self.drive.meanwhile.borrow_mut().take();
                }
                5 => {
                    computer.sync(self.drive).unwrap();
                }
                6 => self.rename_folder(computer),
                _ => self.lock(computer, path),
            }
        }

        /// What was there was seen by who took it away, and is no more.
        fn forget(&mut self, old: &str) {
            self.newest.remove(old);
            self.secrets.remove(old);
        }

        fn write(&mut self, computer: &Computer, path: &str) {
            self.written += 1;
            let text = format!("text{}", self.written);
            if let Some(old) = text_at(computer, path) {
                self.forget(&old);
            }
            if is_locked(computer, path) {
                self.secrets.insert(text.clone());
            }
            computer.put(&format!("{path}={text}"));
            self.newest.insert(text);
        }

        fn rename(&mut self, computer: &Computer, path: &str) {
            let to = self.path();
            if let Some(text) = text_at(computer, path).filter(|_| text_at(computer, to).is_none())
            {
                computer.disk.remove(&format!("/n/{path}"));
                computer.put(&format!("{to}={text}"));
                if is_locked(computer, path) && self.in_notebook() {
                    computer.lock(path, false);
                    computer.lock(to, true);
                }
            }
        }

        fn rename_folder(&mut self, computer: &Computer) {
            let folders = ["A", "B", "B/C", "D"];
            let from = Path::new("/n").join(self.pick(&folders));
            let to = Path::new("/n").join(self.pick(&folders));
            let disk = &computer.disk;
            if !disk.exists(&from) || disk.exists(&to) || to.starts_with(&from) {
                return;
            }
            disk.create_folder(to.parent().unwrap()).unwrap();
            disk.rename(&from, &to).unwrap();
            if self.in_notebook() {
                let private = computer.private.take().into_iter();
                let moved = private.map(|it| match it.strip_prefix(&from) {
                    Ok(way) => to.join(way),
                    Err(_) => it,
                });
                computer.private.replace(moved.collect());
            }
        }

        fn lock(&mut self, computer: &Computer, path: &str) {
            let private = self.is_strict || self.next(3) > 0;
            let Some(text) = text_at(computer, path) else {
                return;
            };
            computer.lock(path, private);
            // Another with the same in it is a note of its own.
            let end = format!("={text}");
            let is_only = |it: &Computer| {
                let tree = it.tree();
                tree.iter().filter(|note| note.ends_with(&end)).count() < 2
            };
            if private && is_only(self.one) && is_only(self.two) {
                self.secrets.insert(text);
            }
        }

        /// What was written and is on neither, once both are the same.
        fn lost(&mut self) -> Vec<String> {
            // A note put in a folder right as that goes to the trash goes too.
            let files = self.drive.files.borrow();
            for note in files.iter().filter(|it| it.swept) {
                let text = String::from_utf8(note.bytes.clone()).unwrap();
                self.newest.remove(&text);
            }
            let tree = self.one.tree();
            let there: BTreeSet<String> = tree
                .iter()
                .filter_map(|it| Some(it.split_once('=')?.1.to_owned()))
                .collect();
            self.newest.difference(&there).cloned().collect()
        }

        /// What is in a note that became private, and shows now.
        fn shown(&self) -> Vec<String> {
            let (mut hidden, mut shown) = (BTreeSet::new(), BTreeSet::new());
            for note in self.one.tree() {
                if let Some((path, text)) = note.split_once('=') {
                    let side = if is_locked(self.one, path) {
                        &mut hidden
                    } else {
                        &mut shown
                    };
                    side.insert(text.to_owned());
                }
            }
            // Two may have the same in them, as one that each renamed.
            shown.retain(|it| self.is_strict && self.secrets.contains(it) && !hidden.contains(it));
            shown.into_iter().collect()
        }
    }

    fn text_at(computer: &Computer, path: &str) -> Option<String> {
        let bytes = computer.disk.get(&format!("/n/{path}"))?;
        Some(String::from_utf8(bytes).unwrap())
    }

    fn is_locked(computer: &Computer, path: &str) -> bool {
        let place = Path::new("/n").join(path);
        computer.private.borrow().contains(&place)
    }

    #[test]
    fn whatever_is_done_on_two_computers_they_end_the_same_and_lose_nothing() {
        for seed in 1..=60_u64 {
            let mut history = History::of(seed);
            for _ in 0..25 {
                history.step();
            }
            let (one, two, drive) = (history.one, history.two, history.drive);
            for _ in 0..4 {
                one.sync(drive).unwrap();
                two.sync(drive).unwrap();
            }
            one.settle(drive);
            two.settle(drive);
            assert_eq!(one.tree(), two.tree(), "{seed}");
            // Folders made at once stay two there, and are one here.
            let mut there = drive.tree();
            there.dedup();
            assert_eq!(one.tree(), there, "{seed}");
            assert_eq!(history.lost(), [""; 0], "{seed}");
            assert_eq!(one.locks(), two.locks(), "{seed}");
            let names = |mut paths: Vec<String>| {
                for path in &mut paths {
                    *path = path.rsplit('/').next().unwrap().to_owned();
                }
                paths.sort();
                paths
            };
            assert_eq!(names(one.locks()), names(drive.private()), "{seed}");
            assert_eq!(history.shown(), [""; 0], "{seed}");
        }
    }
}
