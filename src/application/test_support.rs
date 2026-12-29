//! Helpers shared by the application's tests.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use super::ports::{Archive, ArchiveError, Listed, NoteStore, Packed, Store};
use super::transfer::Profile;
use crate::domain::places::moved;

/// Notes in memory, which can refuse to be read and written.
#[derive(Debug, Default)]
pub struct Memory {
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    folders: RefCell<BTreeSet<PathBuf>>,
    links: RefCell<BTreeMap<PathBuf, PathBuf>>,
    trash: RefCell<Vec<PathBuf>>,
    refuses: Cell<bool>,
    /// What cannot be read, and the folders that another disk is at.
    pub unread: RefCell<BTreeSet<PathBuf>>,
    pub disks: RefCell<BTreeSet<PathBuf>>,
    seconds: Cell<u32>,
}

impl Memory {
    /// The time of the next [`NoteStore::mark`]: a second after the last.
    pub fn next_time(&self) -> String {
        format!("20261228T14{:04}Z", self.seconds.get() + 1)
    }

    #[must_use]
    pub fn with(path: &str, bytes: &[u8]) -> Self {
        let memory = Self::default();
        memory.put(path, bytes);
        memory
    }

    pub fn put(&self, path: &str, bytes: &[u8]) {
        let mut files = self.files.borrow_mut();
        files.insert(path.into(), bytes.to_vec());
        self.folders
            .borrow_mut()
            .extend(Path::new(path).ancestors().skip(1).map(Path::to_owned));
    }

    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.files.borrow().get(Path::new(path)).cloned()
    }

    pub fn remove(&self, path: &str) {
        self.files.borrow_mut().remove(Path::new(path));
    }

    pub fn create_folder_at(&self, path: &str) {
        self.folders.borrow_mut().insert(path.into());
    }

    /// Makes `path` a link to `to`.
    pub fn link(&self, path: &str, to: &str) {
        let mut links = self.links.borrow_mut();
        links.insert(path.into(), to.into());
    }

    /// What was sent to the trash, in order.
    pub fn trashed(&self) -> Vec<String> {
        let trash = self.trash.borrow();
        trash
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    pub fn refuse(&self, refuses: bool) {
        self.refuses.set(refuses);
    }

    fn check(&self) -> io::Result<()> {
        if self.refuses.get() {
            Err(io::ErrorKind::PermissionDenied.into())
        } else {
            Ok(())
        }
    }

    fn check_read(&self, path: &Path) -> io::Result<()> {
        if self.unread.borrow().contains(path) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    fn take(&self, at: &Path) {
        let mut files = self.files.borrow_mut();
        files.retain(|path, _| !path.starts_with(at));
        let mut folders = self.folders.borrow_mut();
        folders.retain(|path| !path.starts_with(at));
    }
}

impl NoteStore for &Memory {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.check()?;
        self.check_read(path)?;
        let files = self.files.borrow();
        let file = files.get(&self.real(path)).cloned();
        file.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.check()?;
        self.put(self.real(path).to_str().unwrap(), bytes);
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        let path = &self.real(path);
        self.files.borrow().contains_key(path) || self.folders.borrow().contains(path)
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.folders.borrow().contains(&self.real(path))
    }

    fn real(&self, path: &Path) -> PathBuf {
        let links = self.links.borrow();
        let mut real = path.to_owned();
        while let Some(to) = links.iter().find_map(|(link, to)| moved(&real, link, to)) {
            real = to;
        }
        real
    }

    fn list(&self, path: &Path) -> io::Result<Vec<Listed>> {
        self.check_read(path)?;
        let real = self.real(path);
        let (files, folders) = (self.files.borrow(), self.folders.borrow());
        let links = self.links.borrow();
        let paths: BTreeSet<&PathBuf> = files.keys().chain(&*folders).chain(links.keys()).collect();
        Ok(paths
            .into_iter()
            .filter(|inside| inside.parent() == Some(&real))
            .map(|inside| Listed {
                name: inside.file_name().unwrap().to_str().unwrap().to_owned(),
                folder: self.is_folder(inside),
            })
            .collect())
    }

    fn mark(&self, bytes: &[u8]) -> (String, String) {
        let time = self.next_time();
        self.seconds.set(self.seconds.get() + 1);
        let code = bytes.iter().map(|&byte| u32::from(byte)).sum::<u32>();
        (time, format!("{code:08x}"))
    }

    fn disk(&self, path: &Path) -> u64 {
        let disks = self.disks.borrow();
        let count = path.ancestors().filter(|it| disks.contains(*it)).count();
        u64::try_from(count).unwrap()
    }

    fn week_ago(&self) -> String {
        "20261221T143203Z".to_owned()
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        self.check()?;
        self.folders.borrow_mut().insert(path.to_owned());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.check()?;
        let files: Vec<_> = self.files.borrow().clone().into_iter().collect();
        let folders = self.folders.borrow().clone();
        self.take(from);
        for (path, bytes) in files {
            if let Some(path) = moved(&path, from, to) {
                self.files.borrow_mut().insert(path, bytes);
            }
        }
        let folders = folders.iter().filter_map(|path| moved(path, from, to));
        self.folders.borrow_mut().extend(folders);
        Ok(())
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        self.check()?;
        if !self.exists(path) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.take(path);
        self.trash.borrow_mut().push(path.to_owned());
        Ok(())
    }
}

/// A value in memory, such as the settings, which can refuse to be written.
#[derive(Debug, Default)]
pub struct Kept<T> {
    pub value: RefCell<T>,
    pub refuses: Cell<bool>,
    pub writes: Cell<usize>,
}

impl<T: Clone> Store<T> for &Kept<T> {
    fn load(&self) -> T {
        self.value.borrow().clone()
    }

    fn save(&self, value: &T) -> io::Result<()> {
        if self.refuses.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        *self.value.borrow_mut() = value.clone();
        self.writes.set(self.writes.get() + 1);
        Ok(())
    }
}

/// An export in memory.
#[derive(Debug, Clone, Default)]
pub struct Parcel {
    pub profile: Profile,
    /// Its files and folders; one with no bytes is a folder.
    pub items: Vec<(String, Option<Vec<u8>>)>,
}

impl Parcel {
    /// Files with what they hold; a name that ends with `/` is of a folder.
    #[must_use]
    pub fn of(files: &[(&str, &str)]) -> Self {
        let item = |&(path, text): &(&str, &str)| match path.strip_suffix('/') {
            Some(folder) => (folder.to_owned(), None),
            None => (path.to_owned(), Some(text.as_bytes().to_vec())),
        };
        Self {
            profile: Profile::default(),
            items: files.iter().map(item).collect(),
        }
    }
}

/// Exports in memory, by their paths. One that is not there is no export, and
/// one can be cut short.
#[derive(Debug, Default)]
pub struct Parcels {
    pub kept: RefCell<BTreeMap<PathBuf, Parcel>>,
    /// After how many items reading fails, when it does.
    pub cut: Cell<Option<usize>>,
}

impl Parcels {
    #[must_use]
    pub fn with(path: &str, parcel: Parcel) -> Self {
        let parcels = Self::default();
        parcels.kept.borrow_mut().insert(path.into(), parcel);
        parcels
    }

    fn get(&self, path: &Path) -> Result<Parcel, ArchiveError> {
        let kept = self.kept.borrow();
        kept.get(path).cloned().ok_or(ArchiveError::Foreign)
    }
}

impl Archive for &Parcels {
    fn pack(
        &self,
        to: &Path,
        profile: &Profile,
        items: &mut dyn Iterator<Item = io::Result<Packed>>,
    ) -> io::Result<()> {
        let items = items.map(|item| item.map(|item| (item.path, item.bytes)));
        let parcel = Parcel {
            profile: profile.clone(),
            items: items.collect::<io::Result<_>>()?,
        };
        self.kept.borrow_mut().insert(to.to_owned(), parcel);
        Ok(())
    }

    fn profile(&self, from: &Path) -> Result<Profile, ArchiveError> {
        Ok(self.get(from)?.profile)
    }

    fn unpack(
        &self,
        from: &Path,
        each: &mut dyn FnMut(Packed) -> io::Result<()>,
    ) -> Result<(), ArchiveError> {
        for (index, (path, bytes)) in self.get(from)?.items.into_iter().enumerate() {
            if self.cut.get() == Some(index) {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            each(Packed { path, bytes })?;
        }
        Ok(())
    }
}
