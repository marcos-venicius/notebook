//! The messages between the page and Rust, as JSON.

use serde::{Deserialize, Serialize};

use crate::application::desk::Choice;

/// What the page says. A tab goes by its id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// The page is drawn, fonts included: the window can be shown.
    Ready,
    /// A link was opened (FR-08), with its address as the note has it.
    OpenLink {
        /// The address.
        address: String,
    },
    /// Open a new note in a new tab.
    NewTab,
    /// Show a tab.
    SelectTab {
        /// Which.
        id: u64,
    },
    /// Move a tab to another place in the strip.
    MoveTab {
        /// Which.
        id: u64,
        /// The place, counted from 0.
        to: usize,
    },
    /// Close a tab.
    CloseTab {
        /// Which.
        id: u64,
    },
    /// A note came to have unsaved changes, or no longer has any (FR-31).
    Modified {
        /// Its tab.
        id: u64,
        /// Whether it has.
        modified: bool,
    },
    /// Save a note.
    Save {
        /// Its tab.
        id: u64,
        /// Its text.
        text: String,
    },
    /// The answer to [`Reply::Closing`].
    CloseAnswer {
        /// What the user chose.
        choice: Choice,
        /// The notes to save, when that is the choice.
        texts: Vec<Text>,
    },
    /// Take what is on disk in place of a note (FR-34).
    Reload {
        /// Its tab.
        id: u64,
    },
    /// Keep a note as it is, whatever is on disk (FR-34).
    Keep {
        /// Its tab.
        id: u64,
    },
}

/// The text of a note.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Text {
    /// Its tab.
    pub id: u64,
    /// The text.
    pub text: String,
}

/// The message in `body`, or `None` when it is not one.
#[must_use]
pub fn decode(body: &str) -> Option<Message> {
    serde_json::from_str(body).ok()
}

/// What Rust tells the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    /// The tabs, in order.
    Tabs {
        /// The id of the one on screen.
        active: u64,
        /// All of them.
        tabs: Vec<TabView>,
    },
    /// A note was saved, as the page last sent it.
    Saved {
        /// Its tab.
        id: u64,
    },
    /// A note was not saved.
    NotSaved {
        /// Its tab.
        id: u64,
        /// Why, or none when the file changed on disk, which the tab's
        /// notice asks about.
        reason: Option<String>,
    },
    /// The text of a note is now this one, from its file.
    Load {
        /// Its tab.
        id: u64,
        /// The text.
        text: String,
    },
    /// What is on disk is not text, so it was not taken.
    NotText {
        /// The tab.
        id: u64,
    },
    /// What is on disk is now this, which the note is compared with.
    OnDisk {
        /// The note's tab.
        id: u64,
        /// The text, or none when there is no file.
        text: Option<String>,
    },
    /// Ask what to do with the unsaved changes of these notes (FR-55).
    Closing {
        /// The notes.
        notes: Vec<Named>,
    },
}

/// A tab, as the strip shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TabView {
    /// Its id.
    pub id: u64,
    /// The note's name.
    pub name: String,
    /// Whether it has unsaved changes.
    pub modified: bool,
    /// What there is to tell of its file: "changed" or "gone" (FR-34).
    pub notice: Option<&'static str>,
}

/// A note and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    /// Its tab.
    pub id: u64,
    /// Its name.
    pub name: String,
}

impl Reply {
    /// The script that hands this to the page (dom/app.js).
    #[must_use]
    pub fn script(&self) -> String {
        let json = serde_json::to_string(self).unwrap_or_default();
        format!("window.notebook({json})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_message() {
        assert_eq!(decode(r#"{"type":"ready"}"#), Some(Message::Ready));
        assert_eq!(
            decode(r#"{"type":"open_link","address":"https://a.b"}"#),
            Some(Message::OpenLink {
                address: "https://a.b".to_owned()
            })
        );
        assert_eq!(
            decode(r#"{"type":"close_answer","choice":"save","texts":[{"id":1,"text":"a"}]}"#),
            Some(Message::CloseAnswer {
                choice: Choice::Save,
                texts: vec![Text {
                    id: 1,
                    text: "a".to_owned()
                }]
            })
        );
    }

    #[test]
    fn ignores_anything_else() {
        for body in ["", "ready", "{}", r#"{"type":"other"}"#] {
            assert_eq!(decode(body), None, "{body}");
        }
    }

    #[test]
    fn writes_a_reply_as_a_script() {
        let reply = Reply::Load {
            id: 1,
            text: "\"a\"\n</script>".to_owned(),
        };
        assert_eq!(
            reply.script(),
            r#"window.notebook({"type":"load","id":1,"text":"\"a\"\n</script>"})"#
        );
        let reply = Reply::NotSaved {
            id: 2,
            reason: None,
        };
        assert_eq!(
            reply.script(),
            r#"window.notebook({"type":"not_saved","id":2,"reason":null})"#
        );
    }
}
