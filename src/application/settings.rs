//! What the user can choose (FR-43): the interface language, the theme, the
//! notes folder and the keys of Helix.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What `config.toml` holds (FR-45).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where notes are kept; none until the user says (FR-21).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// The interface language; the system's until the user says (FR-42).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// The color theme.
    pub theme: Theme,
    /// Whether notes have the modes and the motions of Helix (FR-46).
    pub helix: bool,
}

/// A language the interface is translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
    /// American English, also used when the system's language is neither.
    #[serde(rename = "en-US")]
    EnUs,
}

/// What can be chosen as the interface language (FR-43).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguageChoice {
    /// The system's, or en-US when Notebook does not have it.
    #[serde(rename = "system")]
    System,
    /// This one, whatever the system's.
    #[serde(untagged)]
    Always(Language),
}

impl From<Option<Language>> for LanguageChoice {
    fn from(language: Option<Language>) -> Self {
        language.map_or(Self::System, Self::Always)
    }
}

impl From<LanguageChoice> for Option<Language> {
    fn from(choice: LanguageChoice) -> Self {
        match choice {
            LanguageChoice::System => None,
            LanguageChoice::Always(language) => Some(language),
        }
    }
}

/// The environment variables that name the system's language, in the order
/// gettext reads them. `LANGUAGE` may hold a list separated by colons.
const LOCALE_VARIABLES: [&str; 4] = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];

impl Language {
    /// The language's tag, as the page and the translation files name it.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
        }
    }

    /// The language of a POSIX locale such as `pt_BR.UTF-8`, matched on the
    /// language alone: every Portuguese locale gets pt-BR and every English
    /// one en-US. `None` for any other language, and for `C` and `POSIX`.
    #[must_use]
    pub fn from_locale(locale: &str) -> Option<Self> {
        let language = locale
            .split(['_', '-', '.', '@'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match language.as_str() {
            "pt" => Some(Self::PtBr),
            "en" => Some(Self::EnUs),
            _ => None,
        }
    }

    /// The system's language, from the environment variables `lookup` reads,
    /// or en-US when none of them names a known one (FR-42).
    pub fn from_environment(lookup: impl Fn(&str) -> Option<String>) -> Self {
        LOCALE_VARIABLES
            .iter()
            .filter_map(|name| lookup(name))
            .flat_map(|value| {
                value
                    .split(':')
                    .filter(|locale| !locale.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .find_map(|locale| Self::from_locale(&locale))
            .unwrap_or(Self::EnUs)
    }
}

/// The color theme (FR-41).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Sereno Light or Sereno Dark, following the system as it changes.
    #[default]
    System,
    /// Sereno Dark.
    SerenoDark,
    /// Sereno Light.
    SerenoLight,
}

impl Theme {
    /// The page's `data-theme` value, or `None` to follow the system.
    #[must_use]
    pub const fn attribute(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::SerenoDark => Some("sereno-dark"),
            Self::SerenoLight => Some("sereno-light"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn tags() {
        assert_eq!(Language::PtBr.tag(), "pt-BR");
        assert_eq!(Language::EnUs.tag(), "en-US");
    }

    #[test]
    fn reads_the_language_of_a_locale() {
        assert_eq!(Language::from_locale("pt_BR.UTF-8"), Some(Language::PtBr));
        assert_eq!(Language::from_locale("pt_PT"), Some(Language::PtBr));
        assert_eq!(Language::from_locale("PT"), Some(Language::PtBr));
        assert_eq!(Language::from_locale("pt-BR"), Some(Language::PtBr));
        assert_eq!(Language::from_locale("en_GB.UTF-8"), Some(Language::EnUs));
        assert_eq!(Language::from_locale("en@euro"), Some(Language::EnUs));
        assert_eq!(Language::from_locale("en"), Some(Language::EnUs));
    }

    #[test]
    fn other_locales_have_no_language() {
        assert_eq!(Language::from_locale("fr_FR.UTF-8"), None);
        assert_eq!(Language::from_locale("C"), None);
        assert_eq!(Language::from_locale("POSIX"), None);
        assert_eq!(Language::from_locale(""), None);
        assert_eq!(Language::from_locale("ptx"), None);
    }

    #[test]
    fn the_environment_is_read_in_gettext_order() {
        let lookup = environment(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "pt_BR.UTF-8")]);
        assert_eq!(Language::from_environment(lookup), Language::PtBr);

        let lookup = environment(&[("LANG", "pt_BR.UTF-8"), ("LC_ALL", "en_US.UTF-8")]);
        assert_eq!(Language::from_environment(lookup), Language::EnUs);

        let lookup = environment(&[("LC_ALL", "en_US.UTF-8"), ("LANGUAGE", "pt_BR")]);
        assert_eq!(Language::from_environment(lookup), Language::PtBr);
    }

    #[test]
    fn unknown_languages_fall_through_to_the_next_variable() {
        let lookup = environment(&[("LC_ALL", "C"), ("LANG", "pt_BR.UTF-8")]);
        assert_eq!(Language::from_environment(lookup), Language::PtBr);
    }

    #[test]
    fn the_language_list_is_read_in_order() {
        let lookup = environment(&[("LANGUAGE", "fr::pt_BR:en_US"), ("LANG", "en_US")]);
        assert_eq!(Language::from_environment(lookup), Language::PtBr);
    }

    #[test]
    fn english_when_nothing_is_known() {
        assert_eq!(Language::from_environment(environment(&[])), Language::EnUs);
        let lookup = environment(&[("LANG", "de_DE.UTF-8")]);
        assert_eq!(Language::from_environment(lookup), Language::EnUs);
    }

    #[test]
    fn theme_attributes() {
        assert_eq!(Theme::System.attribute(), None);
        assert_eq!(Theme::SerenoDark.attribute(), Some("sereno-dark"));
        assert_eq!(Theme::SerenoLight.attribute(), Some("sereno-light"));
    }

    #[test]
    fn the_theme_follows_the_system_by_default() {
        assert_eq!(Theme::default(), Theme::System);
    }
}
