//! The use cases: open, edit, save, tabs, managing notes and folders, and the
//! settings. They reach files and settings only through ports (traits).

pub mod desk;
pub mod manager;
pub mod notes;
pub mod ports;
pub mod settings;
pub mod state;

#[cfg(test)]
pub mod test_support;
