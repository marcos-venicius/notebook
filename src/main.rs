//! The `notebook` binary. It only wires the layers together; see the library
//! crate for everything else.
//!
//! Like `presentation::window`, it is left out of mutation testing and
//! checked by running it.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

use notebook::application::desk::Desk;
use notebook::application::settings::{Language, Theme};
use notebook::infrastructure::note_files::NoteFiles;
use notebook::infrastructure::watcher::Watcher;
use notebook::presentation::i18n::Strings;
use notebook::presentation::session::Session;
use notebook::presentation::window::{self, Watch};

/// The watcher, as the window knows it.
struct DiskWatch(Watcher);

impl Watch for DiskWatch {
    fn watch(&mut self, files: BTreeSet<PathBuf>) {
        self.0.watch(files);
    }
}

fn watch(on_change: Box<dyn Fn(Vec<PathBuf>) + Send>) -> Option<Box<dyn Watch>> {
    let watcher = Watcher::new(on_change).ok()?;
    Some(Box::new(DiskWatch(watcher)))
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("notebook {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let language = Language::from_environment(|name| std::env::var(name).ok());
    let strings = Strings::new(language);
    let Some(home) = std::env::home_dir() else {
        eprintln!("notebook: {}", strings.text("error.home"));
        return ExitCode::FAILURE;
    };
    // Until the first run asks for the folder (FR-21).
    let folder = home.join(strings.text("folder.default"));
    let untitled = strings.text("note.untitled").to_owned();
    let session = Session::new(Desk::new(NoteFiles, folder, untitled));
    match window::run(language, Theme::default(), session, watch) {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!(
                "notebook: {}",
                strings.fill("error.window", &[("reason", &reason)])
            );
            ExitCode::FAILURE
        }
    }
}
