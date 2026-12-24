//! The `notebook` binary. It only wires the layers together; see the library
//! crate for everything else.
//!
//! Like `presentation::window`, it is left out of mutation testing and
//! checked by running it.

use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;

use notebook::application::desk::Desk;
use notebook::application::ports::Store;
use notebook::application::settings::{Language, Settings};
use notebook::application::state::State;
use notebook::infrastructure::instance::{self, Instance};
use notebook::infrastructure::note_files::NoteFiles;
use notebook::infrastructure::toml_store::TomlStore;
use notebook::infrastructure::watcher::Watcher;
use notebook::infrastructure::xdg;
use notebook::presentation::cli::{self, Command};
use notebook::presentation::i18n::Strings;
use notebook::presentation::session::{Session, Watched};
use notebook::presentation::window::{self, OnAsked, Watch};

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

fn environment(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn main() -> ExitCode {
    let system = Language::from_environment(environment);
    let Some(home) = std::env::home_dir() else {
        eprintln!("notebook: {}", Strings::new(system).text("error.home"));
        return ExitCode::FAILURE;
    };
    let config = xdg::config_dir(environment).unwrap_or_else(|| home.join(".config/notebook"));
    let settings = TomlStore::<Settings>::new(config.join("config.toml"));
    let strings = Strings::new(settings.load().language.unwrap_or(system));
    match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Open) => {}
        Ok(Command::Help) => {
            print!("{}", cli::usage(&strings));
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("notebook {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(option) => {
            let problem = strings.fill("cli.error.unknown", &[("option", &option)]);
            eprintln!("notebook: {problem}");
            return ExitCode::FAILURE;
        }
    }
    let kept = xdg::state_dir(environment).unwrap_or_else(|| home.join(".local/state/notebook"));
    let socket = environment("XDG_RUNTIME_DIR")
        .map_or_else(|| kept.clone(), PathBuf::from)
        .join("notebook.sock");
    // The launcher gives one or the other.
    let token = environment("XDG_ACTIVATION_TOKEN")
        .or_else(|| environment("DESKTOP_STARTUP_ID"))
        .unwrap_or_default();
    let on_asked: OnAsked = match instance::claim(&socket, &token) {
        Ok(Instance::Told) => return ExitCode::SUCCESS,
        Ok(Instance::First(listener)) => Box::new(move |on_asked| {
            thread::spawn(move || instance::listen(&listener, on_asked));
        }),
        // Two windows are better than none.
        Err(_) => Box::new(|_| {}),
    };
    // What the first run proposes (FR-21).
    let folder = home.join(strings.text("folder.default"));
    let untitled = strings.text("note.untitled").to_owned();
    let desk = Desk::new(NoteFiles, folder, untitled);
    let memory = TomlStore::<State>::new(kept.join("state.toml"));
    let session = Session::new(desk, settings, memory, system, home);
    match window::run(session, watch, on_asked) {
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
