//! The `notebook` binary. It only wires the layers together; see the library
//! crate for everything else.
//!
//! Like `presentation::window`, it is left out of mutation testing and
//! checked by running it.

use std::process::ExitCode;

use notebook::application::settings::{Language, Theme};
use notebook::presentation::i18n::Strings;
use notebook::presentation::window;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("notebook {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let language = Language::from_environment(|name| std::env::var(name).ok());
    match window::run(language, Theme::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            let strings = Strings::new(language);
            eprintln!(
                "notebook: {}",
                strings.fill("error.window", &[("reason", &reason)])
            );
            ExitCode::FAILURE
        }
    }
}
