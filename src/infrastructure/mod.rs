//! The adapters that implement the application's ports: note files, the
//! atomic writer, the trash, the folder watcher, the settings storage, the
//! zip of an export, the socket that keeps Notebook to one window, and what the
//! user's Google account takes: HTTPS, the keyring and the way back from the browser.

pub mod atomic_file;
pub mod https;
pub mod instance;
pub mod keyring;
pub mod note_files;
pub mod sign_in_door;
pub mod toml_store;
pub mod watcher;
pub mod xdg;
pub mod zip_archive;

#[cfg(test)]
mod test_support;
