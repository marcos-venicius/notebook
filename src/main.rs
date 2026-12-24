//! The `notebook` binary. It only wires the layers together; see the library
//! crate for everything else.
//!
//! Like `presentation::window`, it is left out of mutation testing and
//! checked by running it.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook::application::desk::Desk;
use notebook::application::settings::{Language, Settings, Theme};
use notebook::infrastructure::note_files::NoteFiles;
use notebook::infrastructure::toml_store::TomlStore;
use notebook::infrastructure::watcher::Watcher;
use notebook::infrastructure::xdg;
use notebook::presentation::i18n::Strings;
use notebook::presentation::session::{Session, Watched};
use notebook::presentation::window::{self, Watch};

/// The watcher, as the window knows it.
struct DiskWatch(Watcher);

impl Watch for DiskWatch {
    fn watch(&mut self, watched: Watched) {
        self.0.watch(watched.files, watched.folders);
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
    let environment = |name: &str| std::env::var(name).ok();
    let language = Language::from_environment(environment);
    let strings = Strings::new(language);
    let Some(home) = std::env::home_dir() else {
        eprintln!("notebook: {}", strings.text("error.home"));
        return ExitCode::FAILURE;
    };
    let settings = xdg::config_dir(environment)
        .unwrap_or_else(|| home.join(".config/notebook"))
        .join("config.toml");
    // What the first run proposes (FR-21).
    let folder = home.join(strings.text("folder.default"));
    let untitled = strings.text("note.untitled").to_owned();
    let desk = Desk::new(NoteFiles, folder, untitled);
    let session = Session::new(desk, TomlStore::<Settings>::new(settings), home);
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
