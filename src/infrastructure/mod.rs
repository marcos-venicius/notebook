//! The adapters that implement the application's ports: note files, the
//! atomic writer, the trash, the folder watcher and the settings storage.

pub mod atomic_file;
pub mod note_files;

#[cfg(test)]
mod test_support;
