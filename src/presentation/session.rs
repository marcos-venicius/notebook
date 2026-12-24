//! What each message of the page, and each change on disk, leads to. The
//! window only carries it out.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::ipc::{Message, Named, Reply, TabView};
use crate::application::desk::{Closed, Closing, Desk};
use crate::application::notes::SaveError;
use crate::application::ports::NoteStore;
use crate::domain::link::is_web_address;

/// Something for the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Tell the page.
    Tell(Reply),
    /// Show the window, if it is still hidden.
    Reveal,
    /// Open an address in the browser.
    Browse(String),
    /// Close Notebook.
    Exit,
}

/// The open notes, driven by the page.
#[derive(Debug)]
pub struct Session<S> {
    desk: Desk<S>,
}

impl<S: NoteStore> Session<S> {
    /// A session over `desk`.
    #[must_use]
    pub const fn new(desk: Desk<S>) -> Self {
        Self { desk }
    }

    /// The files of the open notes, to be watched.
    #[must_use]
    pub fn files(&self) -> BTreeSet<PathBuf> {
        self.desk.files()
    }

    /// Does what the page asks.
    pub fn receive(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Ready => return vec![self.tabs(), Effect::Reveal],
            Message::OpenLink { address } => {
                let safe = is_web_address(&address);
                return safe
                    .then_some(Effect::Browse(address))
                    .into_iter()
                    .collect();
            }
            Message::NewTab => {
                self.desk.add();
            }
            Message::SelectTab { id } => self.desk.tabs_mut().select(id),
            Message::MoveTab { id, to } => self.desk.tabs_mut().move_to(id, to),
            Message::Modified { id, modified } => {
                if let Some(note) = self.desk.tabs_mut().get_mut(id) {
                    note.modified = modified;
                }
            }
            Message::Save { id, text } => {
                let reply = match self.desk.save(id, text) {
                    Ok(()) => Reply::Saved { id },
                    Err(error) => not_saved(id, &error),
                };
                return vec![self.tabs(), Effect::Tell(reply)];
            }
            Message::CloseTab { id } => {
                let closed = self.desk.close(Closing::Tab(id));
                return self.after(closed);
            }
            Message::CloseAnswer { choice, texts } => {
                let texts = texts.into_iter().map(|note| (note.id, note.text));
                let mut effects = Vec::new();
                let closed = self.desk.answer(choice, texts.collect(), |id| {
                    effects.push(Effect::Tell(Reply::Saved { id }));
                });
                effects.extend(self.after(closed));
                return effects;
            }
            Message::Reload { id } => {
                let reply = match self.desk.reload(id) {
                    Ok(()) => self.load(id),
                    Err(_) => Some(Reply::NotText { id }),
                };
                return self.tabs_and(reply);
            }
            Message::Keep { id } => {
                if let Some(note) = self.desk.tabs_mut().get_mut(id) {
                    note.keep();
                }
                return self.tabs_and(self.on_disk(id));
            }
        }
        vec![self.tabs()]
    }

    /// The window was asked to close.
    pub fn close(&mut self) -> Vec<Effect> {
        let closed = self.desk.close(Closing::App);
        self.after(closed)
    }

    /// The files `changed` may be other than they were.
    pub fn look(&mut self, changed: &[PathBuf]) -> Vec<Effect> {
        let ids = self.desk.look(changed);
        if ids.is_empty() {
            return Vec::new();
        }
        let replies = ids.into_iter().filter_map(|id| self.on_disk(id));
        self.tabs_and(replies)
    }

    fn after(&self, closed: Closed) -> Vec<Effect> {
        match closed {
            Closed::Yes(Closing::App) => vec![Effect::Exit],
            Closed::Yes(Closing::Tab(_)) | Closed::No => vec![self.tabs()],
            Closed::Failed(id, error) => self.tabs_and(Some(not_saved(id, &error))),
            Closed::Ask(ids) => {
                let tabs = self.desk.tabs().iter();
                let notes = tabs.filter(|tab| ids.contains(&tab.id())).map(|tab| Named {
                    id: tab.id(),
                    name: self.desk.name_of(&tab.content),
                });
                vec![Effect::Tell(Reply::Closing {
                    notes: notes.collect(),
                })]
            }
        }
    }

    fn tabs_and(&self, replies: impl IntoIterator<Item = Reply>) -> Vec<Effect> {
        let replies = replies.into_iter().map(Effect::Tell);
        std::iter::once(self.tabs()).chain(replies).collect()
    }

    fn tabs(&self) -> Effect {
        let tabs = self.desk.tabs();
        Effect::Tell(Reply::Tabs {
            active: tabs.active().id(),
            tabs: tabs
                .iter()
                .map(|tab| TabView {
                    id: tab.id(),
                    name: self.desk.name_of(&tab.content),
                    modified: tab.content.modified,
                    notice: tab.content.notice(),
                })
                .collect(),
        })
    }

    fn load(&self, id: u64) -> Option<Reply> {
        let text = self.desk.tabs().get(id)?.saved_text()?.to_owned();
        Some(Reply::Load { id, text })
    }

    fn on_disk(&self, id: u64) -> Option<Reply> {
        let text = self.desk.tabs().get(id)?.saved_text().map(str::to_owned);
        Some(Reply::OnDisk { id, text })
    }
}

fn not_saved(id: u64, error: &SaveError) -> Reply {
    let reason = match error {
        SaveError::Unwritable(error) => Some(error.to_string()),
        SaveError::Changed => None,
    };
    Reply::NotSaved { id, reason }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::desk::Choice;
    use crate::application::test_support::Memory;
    use crate::presentation::ipc::Text;

    const PATH: &str = "/notes/Untitled.md";

    fn session(store: &Memory) -> Session<&Memory> {
        Session::new(Desk::new(store, "/notes".into(), "Untitled".to_owned()))
    }

    /// A session with one note, saved with the text "a".
    fn saved(store: &Memory) -> Session<&Memory> {
        let mut session = session(store);
        session.receive(save(1, "a"));
        session
    }

    fn save(id: u64, text: &str) -> Message {
        Message::Save {
            id,
            text: text.to_owned(),
        }
    }

    fn modified(id: u64) -> Message {
        Message::Modified { id, modified: true }
    }

    /// The effect that draws `tabs`, each with its id, its name, whether it
    /// has unsaved changes, and its notice.
    fn tabs(active: u64, tabs: &[(u64, &str, bool, Option<&'static str>)]) -> Effect {
        let view = |&(id, name, modified, notice): &(u64, &str, bool, Option<&'static str>)| {
            let name = name.to_owned();
            TabView {
                id,
                name,
                modified,
                notice,
            }
        };
        Effect::Tell(Reply::Tabs {
            active,
            tabs: tabs.iter().map(view).collect(),
        })
    }

    fn on_disk(id: u64, text: Option<&str>) -> Effect {
        Effect::Tell(Reply::OnDisk {
            id,
            text: text.map(str::to_owned),
        })
    }

    fn change(session: &mut Session<&Memory>) -> Vec<Effect> {
        session.look(&[PathBuf::from(PATH)])
    }

    #[test]
    fn it_starts_with_a_new_note() {
        let store = Memory::default();
        assert_eq!(
            session(&store).receive(Message::Ready),
            [tabs(1, &[(1, "Untitled", false, None)]), Effect::Reveal]
        );
    }

    #[test]
    fn only_web_addresses_are_opened() {
        let store = Memory::default();
        let mut session = session(&store);
        let mut open = |address: &str| {
            session.receive(Message::OpenLink {
                address: address.to_owned(),
            })
        };
        assert_eq!(
            open("https://a.b"),
            [Effect::Browse("https://a.b".to_owned())]
        );
        assert_eq!(open("file:///etc/passwd"), []);
    }

    #[test]
    fn tabs_are_added_shown_moved_and_closed() {
        let store = Memory::default();
        let mut session = session(&store);
        let one = (1, "Untitled", false, None);
        let two = (2, "Untitled", false, None);
        assert_eq!(session.receive(Message::NewTab), [tabs(2, &[one, two])]);
        assert_eq!(
            session.receive(Message::SelectTab { id: 1 }),
            [tabs(1, &[one, two])]
        );
        assert_eq!(
            session.receive(Message::MoveTab { id: 1, to: 1 }),
            [tabs(1, &[two, one])]
        );
        assert_eq!(
            session.receive(Message::CloseTab { id: 1 }),
            [tabs(2, &[two])]
        );
    }

    #[test]
    fn a_change_marks_the_tab_until_it_is_saved() {
        let store = Memory::default();
        let mut session = session(&store);
        assert_eq!(
            session.receive(modified(1)),
            [tabs(1, &[(1, "Untitled", true, None)])]
        );
        assert_eq!(
            session.receive(save(1, "a")),
            [
                tabs(1, &[(1, "Untitled", false, None)]),
                Effect::Tell(Reply::Saved { id: 1 })
            ]
        );
        assert_eq!(store.get(PATH).unwrap(), b"a");
        assert_eq!(session.files(), BTreeSet::from([PathBuf::from(PATH)]));
        assert_eq!(change(&mut session), [], "its own save");
    }

    #[test]
    fn a_save_that_fails_says_why() {
        let store = Memory::default();
        let mut session = session(&store);
        session.receive(modified(1));
        store.refuse(true);
        assert_eq!(
            session.receive(save(1, "a")),
            [
                tabs(1, &[(1, "Untitled", true, None)]),
                Effect::Tell(Reply::NotSaved {
                    id: 1,
                    reason: Some("permission denied".to_owned())
                })
            ]
        );
    }

    #[test]
    fn a_change_on_disk_is_told_and_can_be_reloaded() {
        let store = Memory::default();
        let mut session = saved(&store);
        store.put(PATH, b"b");
        assert_eq!(
            change(&mut session),
            [
                tabs(1, &[(1, "Untitled", false, Some("changed"))]),
                on_disk(1, Some("a"))
            ]
        );
        assert_eq!(
            session.receive(save(1, "c")),
            [
                tabs(1, &[(1, "Untitled", false, Some("changed"))]),
                Effect::Tell(Reply::NotSaved {
                    id: 1,
                    reason: None
                })
            ]
        );
        assert_eq!(
            session.receive(Message::Reload { id: 1 }),
            [
                tabs(1, &[(1, "Untitled", false, None)]),
                Effect::Tell(Reply::Load {
                    id: 1,
                    text: "b".to_owned()
                })
            ]
        );
    }

    #[test]
    fn a_change_on_disk_can_be_left_aside() {
        let store = Memory::default();
        let mut session = saved(&store);
        store.put(PATH, b"b");
        change(&mut session);
        assert_eq!(
            session.receive(Message::Keep { id: 1 }),
            [
                tabs(1, &[(1, "Untitled", false, None)]),
                on_disk(1, Some("b"))
            ]
        );
        store.remove(PATH);
        assert_eq!(
            change(&mut session),
            [
                tabs(1, &[(1, "Untitled", false, Some("gone"))]),
                on_disk(1, None)
            ]
        );
    }

    #[test]
    fn what_is_not_text_is_not_loaded() {
        let store = Memory::default();
        let mut session = saved(&store);
        store.put(PATH, b"\xff");
        change(&mut session);
        assert_eq!(
            session.receive(Message::Reload { id: 1 }),
            [
                tabs(1, &[(1, "Untitled", false, Some("changed"))]),
                Effect::Tell(Reply::NotText { id: 1 })
            ]
        );
    }

    #[test]
    fn closing_asks_about_unsaved_changes() {
        let store = Memory::default();
        let mut session = saved(&store);
        assert_eq!(session.close(), [Effect::Exit]);
        session.receive(Message::NewTab);
        session.receive(modified(2));
        let asked = [Effect::Tell(Reply::Closing {
            notes: vec![Named {
                id: 2,
                name: "Untitled".to_owned(),
            }],
        })];
        assert_eq!(session.receive(Message::CloseTab { id: 2 }), asked);
        assert_eq!(session.close(), asked);
        let answer = |choice| Message::CloseAnswer {
            choice,
            texts: vec![Text {
                id: 2,
                text: "b".to_owned(),
            }],
        };
        let both = |name| [(1, "Untitled", false, None), (2, name, true, None)];
        assert_eq!(
            session.receive(answer(Choice::Cancel)),
            [tabs(2, &both("Untitled"))]
        );
        session.close();
        store.refuse(true);
        assert_eq!(
            session.receive(answer(Choice::Save)),
            [
                tabs(2, &both("Untitled")),
                Effect::Tell(Reply::NotSaved {
                    id: 2,
                    reason: Some("permission denied".to_owned())
                })
            ]
        );
        store.refuse(false);
        session.close();
        assert_eq!(
            session.receive(answer(Choice::Save)),
            [Effect::Tell(Reply::Saved { id: 2 }), Effect::Exit]
        );
        assert_eq!(store.get("/notes/Untitled 2.md").unwrap(), b"b");
    }
}
