//! Helpers shared by the application's tests.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use super::ports::{Listed, NoteStore, Store};
use crate::domain::places::moved;

/// Notes in memory, which can refuse to be read and written.
#[derive(Debug, Default)]
pub struct Memory {
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    folders: RefCell<BTreeSet<PathBuf>>,
    links: RefCell<BTreeMap<PathBuf, PathBuf>>,
    trash: RefCell<Vec<PathBuf>>,
    refuses: Cell<bool>,
}

impl Memory {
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
        let files = self.files.borrow();
        let file = files.get(&self.real(path)).cloned();
        file.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.check()?;
        self.put(path.to_str().unwrap(), bytes);
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path) || self.folders.borrow().contains(path)
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.folders.borrow().contains(&self.real(path))
    }

    fn real(&self, path: &Path) -> PathBuf {
        let links = self.links.borrow();
        links
            .iter()
            .find_map(|(link, to)| moved(path, link, to))
            .unwrap_or_else(|| path.to_owned())
    }

    fn list(&self, path: &Path) -> io::Result<Vec<Listed>> {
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
