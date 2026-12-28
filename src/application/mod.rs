//! The use cases: open, edit, save, tabs, managing notes and folders, the
//! settings, export and import. They reach files and settings only through ports (traits).

pub mod cloud;
pub mod desk;
pub mod drive;
pub mod images;
pub mod manager;
pub mod notes;
pub mod ports;
pub mod settings;
pub mod state;
pub mod syncing;
pub mod transfer;

#[cfg(test)]
pub mod test_drive;
#[cfg(test)]
pub mod test_support;
