//! The messages between the page and Rust, as JSON.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::application::desk::Choice;
use crate::application::settings::{Language, LanguageChoice, Theme};
use crate::application::state::{ManagerView, View};
use crate::application::transfer::Keep;
use crate::domain::tabs::Which;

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
    /// Keep the notes in this folder, as the user wrote it (FR-21).
    UseFolder {
        /// The folder.
        folder: String,
    },
    /// Open a note, by its path from the notes folder.
    OpenNote {
        /// Its path.
        path: String,
    },
    /// Give the text of a note, to be shown without opening it (FR-25).
    Preview {
        /// Its path.
        path: String,
    },
    /// Make a note or a folder.
    Create {
        /// The folder it goes in; the notes folder when empty.
        parent: String,
        /// Its name, as typed.
        name: String,
        /// Whether it is a folder.
        folder: bool,
    },
    /// Give a note or a folder another name.
    Rename {
        /// Its path.
        path: String,
        /// The name, as typed.
        name: String,
        /// Whether a note with that name may be replaced (FR-52).
        #[serde(default)]
        replace: bool,
    },
    /// Move a note or a folder.
    Move {
        /// Its path.
        path: String,
        /// The folder it goes to; the notes folder when empty.
        parent: String,
        /// Whether a note with its name there may be replaced (FR-52).
        #[serde(default)]
        replace: bool,
    },
    /// Send a note or a folder to the trash.
    Delete {
        /// Its path.
        path: String,
    },
    /// Lock a note, or take its lock away (FR-70).
    Lock {
        /// Its path.
        path: String,
        /// Whether it is to be locked.
        locked: bool,
    },
    /// Show the locked note of a tab, until it is hidden or the tab closes
    /// (FR-70).
    Reveal {
        /// The tab.
        id: u64,
    },
    /// Hide the locked note of a tab again (FR-70).
    Hide {
        /// The tab.
        id: u64,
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
    /// Close a tab, or those around it.
    CloseTab {
        /// That tab.
        id: u64,
        /// Which to close.
        #[serde(default)]
        which: Which,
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
    /// Take what is in Drive in place of a note (FR-79).
    Take {
        /// Its tab.
        id: u64,
        /// Its text, when it has unsaved changes.
        text: Option<String>,
    },
    /// Keep a note as it is, whatever is on disk (FR-34).
    Keep {
        /// Its tab.
        id: u64,
    },
    /// Put in a note the images that were copied (FR-86).
    PasteImages {
        /// Its tab.
        id: u64,
    },
    /// Ask for image files, to be put in a note (FR-86).
    PickImages {
        /// Its tab.
        id: u64,
    },
    /// Put in a note the image files dropped on it (FR-86).
    DropImages {
        /// Its tab.
        id: u64,
        /// The files.
        files: Vec<PathBuf>,
        /// Where in the note.
        at: usize,
    },
    /// Bring in the image that a note has from somewhere else (FR-87).
    BringImage {
        /// Its tab.
        id: u64,
        /// The image's address.
        address: String,
        /// Where in the note it is.
        at: usize,
    },
    /// Get what is in Drive before looking for the images that no note has, or
    /// before cleaning them: a note of another computer may have one (FR-80).
    LookFirst {
        /// Whether it is to clean them.
        clean: bool,
    },
    /// Do not wait for Drive to clean images any more.
    CancelLook,
    /// Look for the images that no note has (FR-88).
    FindUnused {
        /// The texts of the tabs.
        texts: Vec<String>,
    },
    /// Send them to the trash (FR-88).
    CleanUnused {
        /// The texts of the tabs.
        texts: Vec<String>,
    },
    /// Use this language, theme or keys from now on (FR-43); what is not said stays.
    Settings {
        /// The interface language.
        #[serde(default)]
        language: Option<LanguageChoice>,
        /// The color theme.
        #[serde(default)]
        theme: Option<Theme>,
        /// Whether notes have the keys of Helix.
        #[serde(default)]
        helix: Option<bool>,
    },
    /// Connect a Google account (FR-77).
    Connect,
    /// The account that signed in is the right one.
    Accept,
    /// Stop waiting for the sign-in, or let go of who signed in.
    CancelConnect,
    /// Disconnect the account.
    Disconnect,
    /// Close Notebook, as the window's button does (FR-74).
    Quit,
    /// Export the notes and the settings (FR-75).
    Export,
    /// Import an export (FR-76).
    Import {
        /// The notes folder to import it to, as the user wrote it, when there
        /// is none yet.
        #[serde(default)]
        folder: Option<String>,
    },
    /// The answer to [`Reply::Conflicts`].
    ImportAnswer {
        /// What to do with each file, by its path; none to import nothing.
        choices: Option<HashMap<String, Keep>>,
    },
    /// How everything is on screen, to be brought back next time (FR-56).
    Remember {
        /// Whether notes take the whole width of the window (FR-60).
        wide: bool,
        /// The note manager.
        manager: ManagerView,
        /// Each tab.
        tabs: Vec<TabRead>,
    },
}

/// Where the images being brought in go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Errand {
    /// The tab.
    pub id: u64,
    /// Where in the note; where the caret is when there is none.
    pub at: Option<usize>,
    /// The address of the image, already in the note, that they are.
    pub address: Option<String>,
}

/// How the note of a tab is being read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabRead {
    /// The tab.
    pub id: u64,
    /// How.
    pub view: View,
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

/// A file of an import with another in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    /// Its path from the notes folder.
    pub path: String,
    /// The same as it shows: a note's has no extension.
    pub name: String,
}

/// What Rust tells the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    /// Ask where to keep the notes, proposing this folder (FR-21).
    Welcome {
        /// The folder, as the user would write it.
        folder: String,
    },
    /// What the settings are (FR-43).
    Settings {
        /// The language on screen.
        language: Language,
        /// The language chosen, which may be to follow the system's.
        chosen: LanguageChoice,
        /// The theme chosen.
        theme: Theme,
        /// Whether notes have the keys of Helix (FR-46).
        helix: bool,
        /// The interface text, when it is no longer what it was.
        strings: Option<HashMap<String, String>>,
    },
    /// How the sync is (FR-77). Never told by a Notebook that has none.
    Sync {
        /// `"off"`, `"waiting"` for the user to sign in, `"asking"` whether the
        /// account is the right one, `"on"`, or `"again"` when the user has to
        /// sign in again.
        state: &'static str,
        /// The email of the account.
        email: Option<String>,
        /// Whether the sign-in will still hold the next time.
        kept: bool,
        /// What went wrong: `"no_access"` when the user left out the access to
        /// Drive, `"failed"`, or `"not_forgotten"`.
        problem: Option<&'static str>,
        /// What the system said about it.
        reason: Option<String>,
    },
    /// How the notes here and in Drive are, with an account connected (FR-77).
    Standing {
        /// `"same"`, `"sending"`, or what keeps them from being the same:
        /// `"offline"`, `"busy"` when Drive does not answer as it should,
        /// `"full"` when it has no more room, or `"stopped"`.
        state: &'static str,
        /// What the system said about it.
        reason: Option<String>,
    },
    /// Everything goes back to how it was on screen (FR-56).
    Restored {
        /// Whether notes take the whole width of the window (FR-60).
        wide: bool,
        /// The note manager.
        manager: ManagerView,
        /// Each tab that came back.
        tabs: Vec<TabRead>,
    },
    /// The export is done (FR-75).
    Exported {
        /// The file, as the user would write it.
        path: String,
    },
    /// There is no export.
    NotExported {
        /// Why.
        reason: String,
    },
    /// Ask what to do with the files of an import that have another in their
    /// place (FR-76).
    Conflicts {
        /// The files.
        files: Vec<Conflict>,
    },
    /// The import is done.
    Imported {
        /// How many files came in.
        count: usize,
        /// Whether notes now take the whole width of the window.
        wide: bool,
    },
    /// The import stopped.
    NotImported {
        /// `"foreign"` when the file is no export, `"newer"` when a newer
        /// version made it, and `"failed"` when the disk refused something.
        why: &'static str,
        /// What the disk said, when that is why.
        reason: Option<String>,
    },
    /// The folder cannot be used.
    NoFolder {
        /// Why, or none when it does not say the whole way to it.
        reason: Option<String>,
    },
    /// What the notes folder holds (FR-22).
    Tree {
        /// The folder, as the user would write it.
        folder: String,
        /// Every note and folder in it.
        entries: Vec<EntryView>,
    },
    /// Image files were dropped on the window.
    Dropped {
        /// The files.
        files: Vec<PathBuf>,
        /// Where, in the page.
        x: i32,
        /// Where, in the page.
        y: i32,
    },
    /// Images are now in the folder of images (FR-86, FR-87).
    Brought {
        /// Where they go.
        #[serde(flatten)]
        errand: Errand,
        /// Their names.
        names: Vec<String>,
    },
    /// No image was brought in.
    NotBrought {
        /// The tab.
        id: u64,
        /// Why, or none when it is no image.
        reason: Option<String>,
    },
    /// Drive is being looked at before images are cleaned (FR-80).
    Looking,
    /// It was, and the page may go on.
    Looked {
        /// Whether it is to clean them.
        clean: bool,
    },
    /// What there is to clean (FR-88).
    Unused {
        /// How many images no note has.
        count: usize,
        /// How many bytes they take.
        size: usize,
        /// How many more stay for now, for having come in the last week.
        recent: usize,
    },
    /// Images went to the trash.
    Cleaned {
        /// How many.
        count: usize,
    },
    /// Images were not cleaned.
    NotCleaned {
        /// The note, or folder, that cannot be read, when that is why.
        note: Option<String>,
        /// What the disk said, when that is why.
        reason: Option<String>,
        /// Whether it is for what is in Drive: the note changed there, or, with
        /// none, there is no telling what did.
        drive: bool,
    },
    /// A note was opened in a tab, with this text.
    Opened {
        /// The tab.
        id: u64,
        /// The text.
        text: String,
    },
    /// A note was not opened.
    NotOpened {
        /// Its path.
        path: String,
        /// Why, or none when it is not text.
        reason: Option<String>,
    },
    /// The text of a note, asked for with [`Message::Preview`].
    Preview {
        /// Its path.
        path: String,
        /// The text, or none when it cannot be shown.
        text: Option<String>,
    },
    /// A note or folder was made here.
    Created {
        /// Its path.
        path: String,
    },
    /// A note or folder is elsewhere now, by another name or in another
    /// folder. Told before the tree that shows it there.
    Moved {
        /// Where it was.
        from: String,
        /// Where it is; the same when there was nothing to do.
        to: String,
    },
    /// Something has that name there already (FR-52).
    Taken {
        /// The name.
        name: String,
        /// Whether a folder is involved, which is never replaced.
        folder: bool,
    },
    /// The name typed cannot be used: "empty", "hidden" or "slash".
    BadName {
        /// Why.
        why: &'static str,
    },
    /// The disk refused what was asked of the manager.
    Refused {
        /// Why.
        reason: String,
    },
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
        /// Whether it is an export that waits for the answer (FR-75).
        exporting: bool,
        /// The notes.
        notes: Vec<Named>,
    },
}

/// A note or a folder, as the manager shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryView {
    /// Its path from the notes folder.
    pub path: String,
    /// Its name; a note's has no extension.
    pub name: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// Whether it is a folder with something in it that does not show.
    pub others: bool,
    /// Whether it is a note that is locked (FR-70).
    pub locked: bool,
}

/// A tab, as the strip shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TabView {
    /// Its id.
    pub id: u64,
    /// The note's name.
    pub name: String,
    /// The note's path from the notes folder; none for a new note, or for one
    /// in another folder.
    pub path: Option<String>,
    /// The folder it is in: from the notes folder, or, outside it, as the user
    /// would write it. Empty for the notes folder itself and for a new note.
    pub folder: String,
    /// Whether it has unsaved changes.
    pub modified: bool,
    /// Whether the note is locked (FR-70).
    pub locked: bool,
    /// Whether it is locked and not to be shown yet.
    pub hidden: bool,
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
    fn a_tab_closes_alone_unless_the_message_says_so() {
        let close = |which| Some(Message::CloseTab { id: 1, which });
        assert_eq!(decode(r#"{"type":"close_tab","id":1}"#), close(Which::This));
        for (name, which) in [
            ("this", Which::This),
            ("others", Which::Others),
            ("right", Which::Right),
            ("left", Which::Left),
            ("all", Which::All),
        ] {
            let message = format!(r#"{{"type":"close_tab","id":1,"which":"{name}"}}"#);
            assert_eq!(decode(&message), close(which));
        }
    }

    #[test]
    fn a_note_is_replaced_only_when_the_message_says_so() {
        assert_eq!(
            decode(r#"{"type":"move","path":"a.md","parent":""}"#),
            Some(Message::Move {
                path: "a.md".to_owned(),
                parent: String::new(),
                replace: false,
            })
        );
        assert_eq!(
            decode(r#"{"type":"rename","path":"a.md","name":"b","replace":true}"#),
            Some(Message::Rename {
                path: "a.md".to_owned(),
                name: "b".to_owned(),
                replace: true,
            })
        );
    }

    #[test]
    fn exporting_and_importing() {
        assert_eq!(decode(r#"{"type":"export"}"#), Some(Message::Export));
        assert_eq!(
            decode(r#"{"type":"import"}"#),
            Some(Message::Import { folder: None })
        );
        let choices = [
            ("a", Keep::Replace),
            ("b", Keep::Both),
            ("c", Keep::Current),
        ];
        let choices = choices.map(|(path, keep)| (path.to_owned(), keep));
        assert_eq!(
            decode(
                r#"{"type":"import_answer","choices":{"a":"replace","b":"both","c":"current"}}"#
            ),
            Some(Message::ImportAnswer {
                choices: Some(choices.into())
            })
        );
        assert_eq!(
            decode(r#"{"type":"import_answer","choices":null}"#),
            Some(Message::ImportAnswer { choices: None })
        );
    }

    #[test]
    fn images_come_and_say_where_they_go() {
        assert_eq!(
            decode(r#"{"type":"drop_images","id":1,"files":["/a.png"],"at":2}"#),
            Some(Message::DropImages {
                id: 1,
                files: vec!["/a.png".into()],
                at: 2,
            })
        );
        let brought = Reply::Brought {
            errand: Errand {
                id: 1,
                at: Some(2),
                address: None,
            },
            names: vec!["a.png".to_owned()],
        };
        assert_eq!(
            brought.script(),
            r#"window.notebook({"type":"brought","id":1,"at":2,"address":null,"names":["a.png"]})"#
        );
    }

    #[test]
    fn a_setting_may_come_alone() {
        assert_eq!(
            decode(r#"{"type":"settings","theme":"sereno-dark"}"#),
            Some(Message::Settings {
                language: None,
                theme: Some(Theme::SerenoDark),
                helix: None
            })
        );
        assert_eq!(
            decode(r#"{"type":"settings","language":"system"}"#),
            Some(Message::Settings {
                language: Some(LanguageChoice::System),
                theme: None,
                helix: None
            })
        );
        assert_eq!(
            decode(r#"{"type":"settings","language":"pt-BR"}"#),
            Some(Message::Settings {
                language: Some(LanguageChoice::Always(Language::PtBr)),
                theme: None,
                helix: None
            })
        );
        assert_eq!(
            decode(r#"{"type":"settings","helix":true}"#),
            Some(Message::Settings {
                language: None,
                theme: None,
                helix: Some(true)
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
