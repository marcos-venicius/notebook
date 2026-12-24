//! The adapters that implement the application's ports: note files, the
//! atomic writer, the trash, the folder watcher, the settings storage and the
//! socket that keeps Notebook to one window.

pub mod atomic_file;
pub mod instance;
pub mod note_files;
pub mod toml_store;
pub mod watcher;
pub mod xdg;

#[cfg(test)]
mod test_support;
