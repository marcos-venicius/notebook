//! The `notebook` binary. It only wires the layers together; see the library
//! crate for everything else.
//!
//! Like `presentation::window`, it is left out of mutation testing and
//! checked by running it.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use notebook::application::cloud::{Client, Cloud, Notes};
use notebook::application::desk::Desk;
use notebook::application::ports::{NoteStore, Store};
use notebook::application::settings::{Language, Settings};
use notebook::application::state::State;
use notebook::application::syncing::Ledger;
use notebook::infrastructure::https::Https;
use notebook::infrastructure::instance::{self, Instance};
use notebook::infrastructure::keyring::Keyring;
use notebook::infrastructure::note_files::{NoteFiles, computer_and_day, sum};
use notebook::infrastructure::sign_in_door::{Port, page_saying, proof};
use notebook::infrastructure::toml_store::TomlStore;
use notebook::infrastructure::watcher::Watcher;
use notebook::infrastructure::xdg;
use notebook::infrastructure::zip_archive::ZipFiles;
use notebook::presentation::cli::{self, Command};
use notebook::presentation::i18n::Strings;
use notebook::presentation::session::{Session, Watched};
use notebook::presentation::window::{self, MakeCloud, OnAsked, Watch};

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

/// How long the user has to sign in to their Google account.
const TIME_TO_SIGN_IN: Duration = Duration::from_secs(600);

/// How long after a note is saved it is sent (FR-80).
const BEFORE_SENDING: Duration = Duration::from_secs(5);

/// The user's Google account, on a thread of its own, for a binary built with
/// what Notebook is to Google (NFR-10).
fn cloud(farewell: String, ledger: PathBuf) -> MakeCloud {
    Box::new(move |tell| {
        let client = Client::new(
            option_env!("NOTEBOOK_GOOGLE_CLIENT_ID"),
            option_env!("NOTEBOOK_GOOGLE_CLIENT_SECRET"),
        )?;
        let (order, orders) = channel();
        thread::spawn(move || {
            let cloud = Cloud {
                client,
                web: Https::default(),
                vault: Keyring::default(),
                open_door: Port::open,
                prove: proof,
                patience: TIME_TO_SIGN_IN,
                farewell,
                notes: Notes {
                    store: NoteFiles,
                    ledger: TomlStore::<Ledger>::new(ledger),
                    sum,
                    copy: computer_and_day,
                },
                pause: BEFORE_SENDING,
            };
            cloud.run(&orders, &*tell);
        });
        Some(Box::new(move |it| {
            order.send(it).ok();
        }))
    })
}

fn environment(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Hands the terminal back to the shell and keeps running (FR-59). From csview.
///
/// Called once the arguments are checked, so that mistakes still reach the
/// terminal, and the socket is taken, so that a run right after finds this one;
/// but before any thread starts or GTK is touched: forking past either leaves
/// the child holding locks nobody will release. stderr stays attached when it is
/// a terminal, so that a window that fails to open still says why; otherwise it
/// is closed too, so that `notebook | cat` does not hang.
#[allow(unsafe_code)]
fn detach() {
    // SAFETY: the process is single-threaded here, and the child only calls
    // async-signal-safe functions before carrying on.
    unsafe {
        match libc::fork() {
            // Could not fork: staying in the foreground beats not opening.
            -1 => return,
            0 => {}
            _ => libc::_exit(0),
        }
        libc::setsid();
        let devnull = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
        if devnull >= 0 {
            libc::dup2(devnull, libc::STDIN_FILENO);
            libc::dup2(devnull, libc::STDOUT_FILENO);
            if libc::isatty(libc::STDERR_FILENO) != 1 {
                libc::dup2(devnull, libc::STDERR_FILENO);
            }
            if devnull > libc::STDERR_FILENO {
                libc::close(devnull);
            }
        }
    }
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
    let foreground = match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Open { foreground }) => foreground,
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
    };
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
    if !foreground {
        detach();
    }
    // What the first run proposes (FR-21).
    let folder = home.join(strings.text("folder.default"));
    let untitled = strings.text("note.untitled").to_owned();
    let desk = Desk::new(NoteFiles, folder, untitled);
    let memory = TomlStore::<State>::new(kept.join("state.toml"));
    let session = Session::new(desk, settings, memory, ZipFiles, system, home);
    let cloud = cloud(
        page_saying(strings.text("sync.farewell")),
        kept.join("sync.toml"),
    );
    match window::run(
        session,
        watch,
        |path| NoteFiles.read(path),
        (on_asked, cloud),
    ) {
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
