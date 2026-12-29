//! What the use cases need from outside, implemented by the infrastructure.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::cloud::Secret;
use super::transfer::Profile;

/// A value kept between runs, such as the settings.
pub trait Store<T> {
    /// The value, or its default when there is none that can be read.
    fn load(&self) -> T;

    /// Keeps `value`.
    ///
    /// # Errors
    ///
    /// When it cannot be written.
    fn save(&self, value: &T) -> io::Result<()>;
}

/// What a folder holds, one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name, with the extension.
    pub name: String,
    /// Whether it is a folder, or a link to one.
    pub folder: bool,
}

/// Where notes are kept.
pub trait NoteStore {
    /// The bytes of the note at `path`.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// Puts `bytes` in place of the note at `path`, all or nothing (FR-33),
    /// making the folders it is in.
    ///
    /// # Errors
    ///
    /// When it cannot be written; the note is then as it was.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Whether there is anything at `path`: a note, a folder or a link. What
    /// cannot be looked at is taken as there.
    fn exists(&self, path: &Path) -> bool;

    /// Whether there is a folder at `path`, or a link to one.
    fn is_folder(&self, path: &Path) -> bool;

    /// Where `path` leads once its links are followed; `path` itself when it
    /// leads nowhere.
    fn real(&self, path: &Path) -> PathBuf;

    /// What the folder at `path` holds, by name.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    fn list(&self, path: &Path) -> io::Result<Vec<Listed>>;

    /// What tells the image `bytes`, come in now, from any other (FR-84): the
    /// time in UTC, as `20261228T143205Z`, and a code of what is in it, of
    /// eight hexadecimal digits, the same on every computer.
    fn mark(&self, bytes: &[u8]) -> (String, String);

    /// Which disk what is at `path` is on: a number that is the same for all on
    /// one.
    fn disk(&self, path: &Path) -> u64;

    /// The time a week ago, as [`NoteStore::mark`] says it.
    fn week_ago(&self) -> String;

    /// Makes a folder at `path`, and those it is in.
    ///
    /// # Errors
    ///
    /// When it cannot be made. A folder already there is no error.
    fn create_folder(&self, path: &Path) -> io::Result<()>;

    /// Moves what is at `from` to `to`, where there is nothing.
    ///
    /// # Errors
    ///
    /// When it cannot be moved; it is then where it was.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Sends what is at `path` to the system's trash (FR-24).
    ///
    /// # Errors
    ///
    /// When it cannot be sent; it is then where it was.
    fn trash(&self, path: &Path) -> io::Result<()>;
}

/// A file or a folder in an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// Its path from the notes folder.
    pub path: String,
    /// What the file holds; none for a folder.
    pub bytes: Option<Vec<u8>>,
}

/// Why an export could not be read.
#[derive(Debug)]
pub enum ArchiveError {
    /// It is no export of Notebook.
    Foreign,
    /// A newer version of Notebook made it, in a way this one does not know.
    Newer,
    /// The disk refused something.
    Failed(io::Error),
}

impl From<io::Error> for ArchiveError {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

/// The one file that an export is (FR-75).
pub trait Archive {
    /// Writes `profile` and `items` to the file `to`, all or nothing.
    ///
    /// # Errors
    ///
    /// When it cannot be written, or one of the `items` is an error; what was
    /// at `to` is then as it was.
    fn pack(
        &self,
        to: &Path,
        profile: &Profile,
        items: &mut dyn Iterator<Item = io::Result<Packed>>,
    ) -> io::Result<()>;

    /// The profile in the export `from`.
    ///
    /// # Errors
    ///
    /// When it cannot be read, or is no export this version knows.
    fn profile(&self, from: &Path) -> Result<Profile, ArchiveError>;

    /// Gives each file and folder in the export `from` to `each`, stopping at
    /// the first error.
    ///
    /// # Errors
    ///
    /// As [`Archive::profile`], and those of `each`.
    fn unpack(
        &self,
        from: &Path,
        each: &mut dyn FnMut(Packed) -> io::Result<()>,
    ) -> Result<(), ArchiveError>;
}

/// What is wanted of an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// What is there.
    Get,
    /// To make something there.
    Post,
    /// To change what is there.
    Patch,
}

/// Something to ask of the internet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    /// What is wanted.
    pub method: Method,
    /// Where.
    pub address: &'a str,
    /// The access to the user's account, where it is needed.
    pub access: Option<&'a Secret>,
    /// What is sent, after what kind of thing it is.
    pub body: Option<(&'a str, &'a [u8])>,
}

impl std::fmt::Debug for Request<'_> {
    // What is sent may have a secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Request({:?} {})", self.method, self.address)
    }
}

/// What the internet answered.
#[derive(Clone, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status.
    pub status: u16,
    /// What came.
    pub body: Vec<u8>,
}

impl std::fmt::Debug for Answer {
    // What came may be a secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Answer({})", self.status)
    }
}

/// The way to the internet.
pub trait Web {
    /// Sends `request` and waits for the answer.
    ///
    /// # Errors
    ///
    /// When there is no answer, such as with no connection.
    fn send(&self, request: &Request) -> Result<Answer, String>;
}

impl<W: Web + ?Sized> Web for &W {
    fn send(&self, request: &Request) -> Result<Answer, String> {
        (**self).send(request)
    }
}

/// Where the access to the user's account is kept: the system's keyring
/// (NFR-10).
pub trait Vault {
    /// The access kept; none also when there is no keyring, or it stays locked.
    fn load(&self) -> Option<Secret>;

    /// Keeps `secret` in place of the one there was.
    ///
    /// # Errors
    ///
    /// When there is no keyring, or it stays locked.
    fn save(&self, secret: &Secret) -> Result<(), String>;

    /// Forgets the access. With none kept, or no keyring, there is nothing to
    /// do.
    ///
    /// # Errors
    ///
    /// When it cannot be taken out of the keyring.
    fn clear(&self) -> Result<(), String>;
}

/// Where the browser comes back to after the sign-in: an address of this
/// computer, which no other can reach.
pub trait Door {
    /// The address.
    fn address(&self) -> String;

    /// Waits up to `time` for the browser, and gives the path and query it
    /// asked for to `answer`, which says what it is to show; none when what it
    /// asked for is not here.
    fn hear(&self, time: Duration, answer: &mut dyn FnMut(&str) -> Option<String>);
}
