//! The adapters that implement the application's ports: note files, the
//! atomic writer, the trash, the folder watcher, the settings storage, the
//! zip of an export and the socket that keeps Notebook to one window.

pub mod atomic_file;
pub mod instance;
pub mod note_files;
pub mod toml_store;
pub mod watcher;
pub mod xdg;
pub mod zip_archive;

#[cfg(test)]
mod test_support;
