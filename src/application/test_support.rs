//! Helpers shared by the application's tests.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::ports::NoteStore;

/// Notes in memory, which can refuse to be read and written.
#[derive(Debug, Default)]
pub struct Memory {
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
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
    }

    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.files.borrow().get(Path::new(path)).cloned()
    }

    pub fn remove(&self, path: &str) {
        self.files.borrow_mut().remove(Path::new(path));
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
}

impl NoteStore for Memory {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.check()?;
        let files = self.files.borrow();
        let file = files.get(path).cloned();
        file.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.check()?;
        let mut files = self.files.borrow_mut();
        files.insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }
}

impl NoteStore for &Memory {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        (*self).read(path)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        (*self).write(path, bytes)
    }

    fn exists(&self, path: &Path) -> bool {
        (*self).exists(path)
    }
}
