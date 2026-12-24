//! Tells when the open files change on disk (FR-34), and when something comes
//! into the notes folder or leaves it (FR-26). Adapted from csview's
//! watcher: one watch on each folder that holds an open file, since editors
//! save by writing another file and renaming it over the original, which a
//! watch on the file itself would not follow.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use notify::event::{EventKind, ModifyKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

/// A save arrives as several events: what lands within this much of the
/// last one is told once.
const DEBOUNCE: Duration = Duration::from_millis(150);

/// Watches the files and folders it is given; stops when dropped.
#[derive(Debug)]
pub struct Watcher {
    inner: RecommendedWatcher,
    /// What the events are filtered by.
    wanted: Arc<Mutex<Wanted>>,
    /// The folders watched, those of the files included.
    folders: BTreeSet<PathBuf>,
}

/// What to tell of.
#[derive(Debug, Default)]
struct Wanted {
    /// The files whose content matters.
    files: BTreeSet<PathBuf>,
    /// The folders of which only what they hold does.
    folders: BTreeSet<PathBuf>,
}

impl Wanted {
    /// What an event of this `kind` on `path` tells of: the file, the folder
    /// it is in, or both.
    fn told(&self, kind: EventKind, path: &Path) -> Vec<PathBuf> {
        let mut told = Vec::new();
        if changes_content(kind) && self.files.contains(path) {
            told.push(path.to_owned());
        }
        if let Some(folder) = path.parent()
            && changes_names(kind)
            && self.folders.contains(folder)
        {
            told.push(folder.to_owned());
        }
        told
    }
}

impl Watcher {
    /// A watcher that calls `on_change` with the files and folders that
    /// changed, a burst of events at a time, from a thread of its own.
    ///
    /// # Errors
    ///
    /// When the system cannot watch files.
    pub fn new<F>(on_change: F) -> notify::Result<Self>
    where
        F: Fn(Vec<PathBuf>) + Send + 'static,
    {
        let wanted = Arc::new(Mutex::new(Wanted::default()));
        let watched = Arc::clone(&wanted);
        let (sender, receiver) = mpsc::channel();
        let inner = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            let Ok(event) = event else {
                return;
            };
            let wanted = watched.lock().unwrap_or_else(PoisonError::into_inner);
            for path in event.paths {
                for told in wanted.told(event.kind, &path) {
                    sender.send(told).ok();
                }
            }
        })?;
        thread::spawn(move || debounce(&receiver, DEBOUNCE, on_change));
        Ok(Self {
            inner,
            wanted,
            folders: BTreeSet::new(),
        })
    }

    /// Watches `files`, and what `holders` hold, from now on, and no others. A
    /// folder that cannot be watched is left out: what is in it is not told of.
    pub fn watch(&mut self, files: BTreeSet<PathBuf>, holders: BTreeSet<PathBuf>) {
        let folders = &folders(&files) | &holders;
        for gone in self.folders.difference(&folders) {
            self.inner.unwatch(gone).ok();
        }
        let mut watched = BTreeSet::new();
        for folder in &folders {
            let ok = self.folders.contains(folder)
                || self
                    .inner
                    .watch(folder, RecursiveMode::NonRecursive)
                    .is_ok();
            if ok {
                watched.insert(folder.clone());
            }
        }
        self.folders = watched;
        *self.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Wanted {
            files,
            folders: holders,
        };
    }
}

/// The folders that hold `files`.
fn folders(files: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    files
        .iter()
        .filter_map(|file| file.parent())
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect()
}

/// Whether an event may have changed what a file holds. Reads are not, or
/// Notebook reading a file would tell of a change; nor are permissions.
fn changes_content(kind: EventKind) -> bool {
    match kind {
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Any => true,
        EventKind::Modify(modify) => !matches!(modify, ModifyKind::Metadata(_)),
        EventKind::Access(_) | EventKind::Other => false,
    }
}

/// Whether an event is of something that came, went or got another name.
const fn changes_names(kind: EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Name(_))
            | EventKind::Any
    )
}

/// Waits for a file to change, gathers the files of the rest of the burst
/// until `quiet` passes with none, and tells of them once each. What is left
/// when the sender goes is told too.
fn debounce<F: Fn(Vec<PathBuf>)>(receiver: &Receiver<PathBuf>, quiet: Duration, on_change: F) {
    while let Ok(first) = receiver.recv() {
        let mut changed = BTreeSet::from([first]);
        let last = loop {
            match receiver.recv_timeout(quiet) {
                Ok(path) => {
                    changed.insert(path);
                }
                Err(RecvTimeoutError::Timeout) => break false,
                Err(RecvTimeoutError::Disconnected) => break true,
            }
        };
        on_change(changed.into_iter().collect());
        if last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use notify::event::{AccessKind, CreateKind, DataChange, MetadataKind, RemoveKind};

    use super::*;
    use crate::infrastructure::test_support::TempPath;

    fn paths(names: &[&str]) -> BTreeSet<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn only_what_writes_a_file_counts() {
        assert!(changes_content(EventKind::Create(CreateKind::File)));
        assert!(changes_content(EventKind::Remove(RemoveKind::File)));
        assert!(changes_content(EventKind::Any));
        assert!(changes_content(EventKind::Modify(ModifyKind::Data(
            DataChange::Content
        ))));
        assert!(changes_content(EventKind::Modify(ModifyKind::Name(
            notify::event::RenameMode::To
        ))));
        assert!(!changes_content(EventKind::Modify(ModifyKind::Metadata(
            MetadataKind::Permissions
        ))));
        assert!(!changes_content(EventKind::Access(AccessKind::Read)));
        assert!(!changes_content(EventKind::Other));
    }

    #[test]
    fn a_folder_is_told_of_only_when_what_it_holds_changes() {
        let wanted = Wanted {
            files: paths(&["/n/a.md"]),
            folders: paths(&["/n"]),
        };
        let told = |kind, path: &str| wanted.told(kind, Path::new(path));
        let written = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        let renamed = EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::To));
        assert_eq!(told(written, "/n/a.md"), [PathBuf::from("/n/a.md")]);
        assert_eq!(told(written, "/n/b.md"), [] as [PathBuf; 0]);
        for kind in [
            renamed,
            EventKind::Create(CreateKind::File),
            EventKind::Remove(RemoveKind::Folder),
            EventKind::Any,
        ] {
            assert_eq!(told(kind, "/n/b.md"), [PathBuf::from("/n")]);
            assert_eq!(told(kind, "/n/c/b.md"), [] as [PathBuf; 0]);
        }
        assert_eq!(
            told(renamed, "/n/a.md"),
            [PathBuf::from("/n/a.md"), PathBuf::from("/n")]
        );
    }

    #[test]
    fn a_folder_is_watched_once_for_its_files() {
        let files = paths(&["/a/x.md", "/a/y.md", "/b/z.md", "w.md"]);
        assert_eq!(folders(&files), paths(&["/a", "/b"]));
    }

    #[test]
    fn a_burst_is_told_once_each_file() {
        let (sender, receiver) = mpsc::channel();
        for name in ["/a.md", "/b.md", "/a.md"] {
            sender.send(PathBuf::from(name)).unwrap();
        }
        drop(sender);
        let told = Mutex::new(Vec::new());
        debounce(&receiver, Duration::from_secs(60), |files| {
            told.lock().unwrap().push(files);
        });
        assert_eq!(
            told.into_inner().unwrap(),
            [vec![PathBuf::from("/a.md"), PathBuf::from("/b.md")]]
        );
    }

    #[test]
    fn bursts_apart_are_told_apart() {
        let (sender, receiver) = mpsc::channel();
        let (told_sender, told) = mpsc::channel();
        let quiet = Duration::from_millis(20);
        let worker = thread::spawn(move || {
            debounce(&receiver, quiet, |files| told_sender.send(files).unwrap());
        });
        sender.send(PathBuf::from("/a.md")).unwrap();
        let first = told.recv_timeout(Duration::from_secs(5)).expect("told");
        assert_eq!(first, [PathBuf::from("/a.md")]);
        sender.send(PathBuf::from("/b.md")).unwrap();
        let second = told.recv_timeout(Duration::from_secs(5)).expect("told");
        assert_eq!(second, [PathBuf::from("/b.md")]);
        drop(sender);
        worker.join().unwrap();
        assert!(told.try_recv().is_err(), "nothing more");
    }

    /// Waits a little longer than a burst takes to be told for the watcher to
    /// tell of `file`, and gives whether it did.
    fn told_of(told: &Receiver<Vec<PathBuf>>, file: &Path) -> bool {
        let deadline = Instant::now() + DEBOUNCE * 3;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match told.recv_timeout(left) {
                Ok(files) if files.iter().any(|path| path == file) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    #[test]
    fn a_file_saved_through_a_rename_is_told_of() -> std::io::Result<()> {
        let folder = TempPath::new();
        fs::create_dir(&folder.0)?;
        let folder_path = fs::canonicalize(&folder.0)?;
        let file = folder_path.join("note.md");
        let other = folder_path.join("other.md");
        fs::write(&file, b"a\n1\n")?;
        fs::write(&other, b"b\n")?;
        let (sender, told) = mpsc::channel();
        let mut watcher = Watcher::new(move |files| {
            sender.send(files).ok();
        })
        .expect("a watcher");
        watcher.watch(BTreeSet::from([file.clone()]), BTreeSet::new());
        assert_eq!(watcher.folders, BTreeSet::from([folder_path.clone()]));

        // The folder of a file may also be one whose contents are watched.
        let holders = BTreeSet::from([folder_path.clone()]);
        watcher.watch(BTreeSet::from([file.clone()]), holders);
        assert_eq!(watcher.folders, BTreeSet::from([folder_path.clone()]));
        watcher.watch(BTreeSet::from([file.clone()]), BTreeSet::new());

        fs::write(&other, b"c\n")?;
        let saved = folder_path.join("note.md.tmp");
        fs::write(&saved, b"a\n2\n")?;
        fs::rename(&saved, &file)?;
        let files = told.recv_timeout(Duration::from_secs(5)).expect("told");
        assert_eq!(files, std::slice::from_ref(&file), "only the file watched");

        watcher.watch(BTreeSet::new(), BTreeSet::from([folder_path.clone()]));
        fs::write(folder_path.join("new.md"), b"")?;
        assert!(told_of(&told, &folder_path), "something new in it");

        watcher.watch(BTreeSet::new(), BTreeSet::new());
        assert!(watcher.folders.is_empty());
        fs::write(&file, b"a\n3\n")?;
        assert!(!told_of(&told, &file), "no longer watched");
        Ok(())
    }

    #[test]
    fn a_folder_that_cannot_be_watched_is_left_out() {
        let mut watcher = Watcher::new(|_| {}).expect("a watcher");
        let missing = TempPath::new();
        watcher.watch(BTreeSet::from([missing.0.join("note.md")]), BTreeSet::new());
        assert!(watcher.folders.is_empty());
    }
}
