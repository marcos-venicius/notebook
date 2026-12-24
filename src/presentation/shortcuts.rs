//! The keyboard shortcuts, in one place (FR-44): `page/shortcuts.json` feeds
//! `--help`, and the page's keys, tooltips and help.

use serde::Deserialize;

/// The list, as the page reads it. Those with `note` work in the note, and
/// the others anywhere in the window.
pub const SOURCE: &str = include_str!("page/shortcuts.json");

/// One action and the keys that trigger it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Shortcut {
    /// The action's name. Its text is the translation key `action.<id>`.
    pub id: String,
    /// The key combinations, any of which triggers the action.
    pub keys: Vec<String>,
}

/// Every shortcut, in the order `--help` lists them.
#[must_use]
pub fn shortcuts() -> Vec<Shortcut> {
    serde_json::from_str(SOURCE).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn no_action_and_no_key_is_there_twice() {
        let all = shortcuts();
        let ids: HashSet<_> = all.iter().map(|shortcut| &shortcut.id).collect();
        assert!(ids.len() > 10);
        assert_eq!(ids.len(), all.len());
        let keys: Vec<_> = all.iter().flat_map(|shortcut| &shortcut.keys).collect();
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len());
    }
}
