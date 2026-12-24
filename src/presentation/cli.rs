//! The command line: what it asks for, and the help text. Adapted from
//! csview.

use std::fmt::Write as _;

use super::i18n::Strings;
use super::shortcuts::shortcuts;

/// What a run of `notebook` was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Print the help and stop.
    Help,
    /// Print the version and stop.
    Version,
    /// Open the window.
    Open {
        /// Whether to stay attached to the terminal.
        foreground: bool,
    },
}

/// The options, as `--help` lists them: the spelling and the text's key.
const OPTIONS: [(&str, &str); 3] = [
    ("-f, --foreground", "cli.option.foreground"),
    ("-h, --help", "cli.option.help"),
    ("-V, --version", "cli.option.version"),
];

/// Reads the arguments, without the program's name.
///
/// # Errors
///
/// The first argument that is not an option of Notebook's.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut foreground = false;
    for argument in args {
        match argument.as_str() {
            "-f" | "--foreground" => foreground = true,
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            _ => return Err(argument),
        }
    }
    Ok(Command::Open { foreground })
}

/// The `--help` text.
#[must_use]
pub fn usage(strings: &Strings) -> String {
    let options =
        OPTIONS.map(|(spelling, key)| (spelling.to_owned(), strings.text(key).to_owned()));
    let keys: Vec<_> = shortcuts()
        .into_iter()
        .map(|shortcut| {
            let action = strings.text(&format!("action.{}", shortcut.id)).to_owned();
            (shortcut.keys.join(" / "), action)
        })
        .collect();
    let lengths = options.iter().chain(&keys).map(|(left, _)| left.len());
    let width = lengths.max().unwrap_or_default();
    let mut text = format!(
        "notebook {}\n{}\n",
        env!("CARGO_PKG_VERSION"),
        strings.text("cli.description")
    );
    for (title, lines) in [("cli.options", &options[..]), ("cli.shortcuts", &keys)] {
        writeln!(text, "\n{}:", strings.text(title)).ok();
        for (left, right) in lines {
            writeln!(text, "  {left:width$}  {right}").ok();
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::settings::Language;

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|&arg| arg.to_owned()))
    }

    #[test]
    fn reads_what_is_asked_for() {
        assert_eq!(run(&[]), Ok(Command::Open { foreground: false }));
        assert_eq!(run(&["-f"]), Ok(Command::Open { foreground: true }));
        assert_eq!(
            run(&["--foreground"]),
            Ok(Command::Open { foreground: true })
        );
        assert_eq!(run(&["-f", "-h"]), Ok(Command::Help));
        assert_eq!(run(&["-f", "--what"]), Err("--what".to_owned()));
        assert_eq!(run(&["-h"]), Ok(Command::Help));
        assert_eq!(run(&["--help", "--what"]), Ok(Command::Help));
        assert_eq!(run(&["-V"]), Ok(Command::Version));
        assert_eq!(run(&["--version"]), Ok(Command::Version));
        assert_eq!(run(&["--what", "-h"]), Err("--what".to_owned()));
        assert_eq!(run(&["note.md"]), Err("note.md".to_owned()));
    }

    #[test]
    fn the_help_lists_the_options_and_every_shortcut() {
        let text = usage(&Strings::new(Language::EnUs));
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("notebook "));
        assert!(lines.contains(&"Options:"));
        assert!(lines.contains(&"  -f, --foreground       Stay attached to the terminal"));
        assert!(lines.contains(&"  -h, --help             Show this help"));
        assert!(lines.contains(&"  Ctrl+N / Ctrl+T        New note"));
        assert!(lines.contains(&"  Ctrl+Shift+Z / Ctrl+Y  Redo"));
        assert!(!text.contains("action."), "{text}");
        assert!(!text.contains("cli."), "{text}");
        let portuguese = usage(&Strings::new(Language::PtBr));
        assert!(!portuguese.contains("action."), "{portuguese}");
        assert_eq!(portuguese.lines().count(), text.lines().count());
    }
}
