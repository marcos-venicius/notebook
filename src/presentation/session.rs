//! What each message of the page, and each change on disk, leads to. The
//! window only carries it out.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::i18n::Strings;
use super::ipc::{EntryView, Message, Named, Reply, TabRead, TabView};
use crate::application::desk::{Closed, Closing, Desk, Opened};
use crate::application::manager::{Entry, Moved, Refusal};
use crate::application::notes::{OpenError, OpenNote, SaveError};
use crate::application::ports::{NoteStore, Store};
use crate::application::settings::{Language, Settings, Theme};
use crate::application::state::{Geometry, KeptTab, State, View};
use crate::domain::link::{is_web_address, note_path};
use crate::domain::names::{NameError, note_name};
use crate::domain::places::{expanded, linked, relative, shortened, within};
use crate::domain::tabs::Tab;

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

/// What to be told of when it changes on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watched {
    /// The files of the open notes, for their content.
    pub files: BTreeSet<PathBuf>,
    /// The notes folder and those in it, for what they hold.
    pub folders: BTreeSet<PathBuf>,
}

/// The open notes and the manager, driven by the page.
#[derive(Debug)]
pub struct Session<S, C, M> {
    desk: Desk<S>,
    settings: C,
    memory: M,
    /// The language on screen.
    language: Language,
    /// The user's home folder, which `~` stands for.
    home: PathBuf,
    /// Whether the user said where to keep the notes. Until then, nothing but
    /// that is done.
    settled: bool,
    /// What the notes folder held when the page was last told.
    tree: Vec<Entry>,
    /// How everything is, as last kept in `memory`.
    state: State,
    /// How the note of each tab is being read, as the page last said.
    views: HashMap<u64, View>,
    /// Whether everything is back to how it was (FR-56). Until then, what is
    /// on screen is not worth keeping.
    restored: bool,
}

impl<S: NoteStore, C: Store<Settings>, M: Store<State>> Session<S, C, M> {
    /// A session over `desk`, in the language of the `settings` or, when they
    /// say none, in `language`. The notes go to the folder in the `settings`
    /// or, when there is none or it is no longer there, where the user says,
    /// which `desk` proposes. `memory` holds how everything was.
    #[must_use]
    pub fn new(
        mut desk: Desk<S>,
        settings: C,
        memory: M,
        language: Language,
        home: PathBuf,
    ) -> Self {
        let kept = settings.load();
        let settled = kept.folder.is_some_and(|folder| desk.return_to(folder));
        let language = kept.language.unwrap_or(language);
        desk.call_new(Strings::new(language).text("note.untitled").to_owned());
        let state = memory.load();
        desk.keep_locked(state.locked.clone());
        Self {
            desk,
            settings,
            state,
            memory,
            language,
            home,
            settled,
            tree: Vec::new(),
            views: HashMap::new(),
            restored: false,
        }
    }

    /// The language on screen.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// The theme chosen.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.settings.load().theme
    }

    /// The window as it was last time.
    #[must_use]
    pub const fn window(&self) -> Option<Geometry> {
        self.state.window
    }

    /// The window is now like this, which is kept with the rest.
    pub const fn resized(&mut self, window: Geometry) {
        self.state.window = Some(window);
    }

    /// What is to be watched.
    #[must_use]
    pub fn watched(&self) -> Watched {
        if !self.settled {
            return Watched::default();
        }
        let root = self.desk.folder();
        let inside = self.tree.iter().filter(|entry| entry.folder);
        Watched {
            files: self.desk.files(),
            folders: inside
                .filter_map(|entry| within(root, &entry.path))
                .chain([root.to_owned()])
                .collect(),
        }
    }

    /// Does what the page asks.
    pub fn receive(&mut self, message: Message) -> Vec<Effect> {
        let effects = match message {
            Message::Ready => {
                let mut effects = vec![self.told_settings(&self.settings.load(), None)];
                if self.settled {
                    effects.extend(self.start());
                } else {
                    let folder = shortened(self.desk.folder(), &self.home);
                    effects.push(Effect::Tell(Reply::Welcome { folder }));
                }
                effects.push(Effect::Reveal);
                effects
            }
            Message::UseFolder { folder } => self.settle_in(&folder),
            Message::Settings {
                language,
                theme,
                helix,
            } => self.set(language, theme, helix),
            Message::Remember {
                wide,
                manager,
                tabs,
            } => {
                if self.restored {
                    self.state.wide = wide;
                    self.state.manager = manager;
                    self.views = tabs.into_iter().map(|tab| (tab.id, tab.view)).collect();
                    self.keep(true);
                }
                return Vec::new();
            }
            message if self.settled => self.act(message),
            _ => Vec::new(),
        };
        self.keep(false);
        effects
    }

    /// Keeps how everything is, when that changed or `always`. A failure to
    /// write it only costs that.
    fn keep(&mut self, always: bool) {
        if !self.restored {
            return;
        }
        let shown = self.desk.tabs().active().id();
        let kept = |tab: &Tab<OpenNote>| {
            Some(KeptTab {
                path: tab.content.path()?.to_owned(),
                shown: tab.id() == shown,
                view: self.views.get(&tab.id()).copied().unwrap_or_default(),
            })
        };
        let tabs: Vec<KeptTab> = self.desk.tabs().iter().filter_map(kept).collect();
        let locked = self.desk.locked();
        if always || tabs != self.state.tabs || *locked != self.state.locked {
            self.state.tabs = tabs;
            self.state.locked.clone_from(locked);
            self.memory.save(&self.state).ok();
        }
    }

    /// Brings back the tabs there were, and says how everything was (FR-56).
    fn restore(&mut self) -> Vec<Effect> {
        self.restored = true;
        let mut effects = Vec::new();
        let mut tabs = Vec::new();
        let mut shown = None;
        for kept in self.state.tabs.clone() {
            // One that is gone, or that cannot be read, does not come back.
            if let Ok(Opened::In(id)) = self.desk.open(&kept.path) {
                let text = self.text_of(id).unwrap_or_default();
                effects.push(Effect::Tell(Reply::Opened { id, text }));
                self.views.insert(id, kept.view);
                tabs.push(TabRead {
                    id,
                    view: kept.view,
                });
                shown = shown.or(kept.shown.then_some(id));
            }
        }
        if let Some(id) = shown {
            self.desk.tabs_mut().select(id);
        }
        let manager = self.state.manager.clone();
        effects.push(Effect::Tell(Reply::Restored {
            wide: self.state.wide,
            manager,
            tabs,
        }));
        effects
    }

    /// Takes a language, a theme or the keys of Helix, and uses it at once.
    fn set(
        &mut self,
        language: Option<Language>,
        theme: Option<Theme>,
        helix: Option<bool>,
    ) -> Vec<Effect> {
        let mut settings = self.settings.load();
        settings.language = language.or(settings.language);
        settings.theme = theme.unwrap_or(settings.theme);
        settings.helix = helix.unwrap_or(settings.helix);
        // What cannot be written still holds until Notebook closes.
        self.settings.save(&settings).ok();
        let mut effects = Vec::new();
        let mut texts = None;
        if let Some(language) = language {
            self.language = language;
            let strings = Strings::new(language);
            self.desk.call_new(strings.text("note.untitled").to_owned());
            texts = Some(strings.texts().clone());
        }
        effects.push(self.told_settings(&settings, texts));
        if self.settled {
            effects.push(self.tabs());
        }
        effects
    }

    fn told_settings(
        &self,
        settings: &Settings,
        strings: Option<HashMap<String, String>>,
    ) -> Effect {
        Effect::Tell(Reply::Settings {
            language: self.language,
            theme: settings.theme,
            helix: settings.helix,
            strings,
        })
    }

    fn act(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::OpenLink { address } => self.follow(address),
            Message::OpenNote { path } => match within(self.desk.folder(), &path) {
                Some(place) => self.open(&place),
                None => Vec::new(),
            },
            Message::Preview { path } => {
                let text = self.desk.peek(&path);
                vec![Effect::Tell(Reply::Preview { path, text })]
            }
            Message::Create {
                parent,
                name,
                folder,
            } => {
                let created = if folder {
                    self.desk.create_folder(&parent, &name)
                } else {
                    self.desk.create_note(&parent, &name)
                };
                match created {
                    Ok(path) => self.changed(Reply::Created { path }, &[]),
                    Err(refusal) => vec![refused(refusal)],
                }
            }
            Message::Rename {
                path,
                name,
                replace,
            } => {
                let moved = self.desk.rename(&path, &name, replace);
                self.moved(path, moved)
            }
            Message::Move {
                path,
                parent,
                replace,
            } => {
                let moved = self.desk.move_into(&path, &parent, replace);
                self.moved(path, moved)
            }
            Message::Delete { path } => match self.desk.delete(&path) {
                Ok(pending) => {
                    let mut effects = self.refresh();
                    effects.extend(self.tabs_and_disk(&pending));
                    effects
                }
                Err(refusal) => vec![refused(refusal)],
            },
            Message::Lock { path, locked } => {
                if let Some(place) = within(self.desk.folder(), &path) {
                    self.desk.set_locked(place, locked);
                }
                vec![self.whole_tree(), self.tabs()]
            }
            message => self.act_on_tabs(message),
        }
    }

    fn act_on_tabs(&mut self, message: Message) -> Vec<Effect> {
        match message {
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
            Message::Reveal { id } => {
                if let Some(note) = self.desk.tabs_mut().get_mut(id) {
                    note.revealed = true;
                }
            }
            Message::Save { id, text } => {
                let reply = match self.desk.save(id, text) {
                    Ok(()) => Reply::Saved { id },
                    Err(error) => not_saved(id, &error),
                };
                let mut effects = self.refresh();
                effects.extend([self.tabs(), Effect::Tell(reply)]);
                return effects;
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
            _ => return Vec::new(),
        }
        vec![self.tabs()]
    }

    /// The window was asked to close.
    pub fn close(&mut self) -> Vec<Effect> {
        let closed = self.desk.close(Closing::App);
        self.after(closed)
    }

    /// Looks again at everything on disk, for what no one told of.
    pub fn look_at_all(&mut self) -> Vec<Effect> {
        let Watched { files, folders } = self.watched();
        let all: Vec<PathBuf> = files.into_iter().chain(folders).collect();
        self.look(&all)
    }

    /// The files and folders `changed` may be other than they were.
    pub fn look(&mut self, changed: &[PathBuf]) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.watched().folders.iter().any(|it| changed.contains(it)) {
            effects = self.refresh();
        }
        let ids = self.desk.look(changed);
        if !ids.is_empty() {
            effects.extend(self.tabs_and_disk(&ids));
        }
        effects
    }

    /// Keeps the notes in `folder`, as the user wrote it, from now on.
    fn settle_in(&mut self, folder: &str) -> Vec<Effect> {
        let refused = |reason| vec![Effect::Tell(Reply::NoFolder { reason })];
        let Some(folder) = expanded(folder, &self.home) else {
            return refused(None);
        };
        let kept = self.desk.settle_in(folder.clone()).and_then(|()| {
            let mut settings = self.settings.load();
            settings.folder = Some(folder);
            self.settings.save(&settings)
        });
        match kept {
            Ok(()) => {
                self.settled = true;
                self.start()
            }
            Err(error) => refused(Some(error.to_string())),
        }
    }

    /// All there is to show.
    fn start(&mut self) -> Vec<Effect> {
        self.tree = self.desk.tree();
        let mut effects = vec![self.whole_tree()];
        if !self.restored {
            effects.extend(self.restore());
        }
        effects.push(self.tabs());
        effects
    }

    /// Opens what a link in the note on screen leads to (FR-08).
    fn follow(&mut self, address: String) -> Vec<Effect> {
        if is_web_address(&address) {
            return vec![Effect::Browse(address)];
        }
        let root = self.desk.folder();
        let note = self.desk.tabs().active().content.path();
        let folder = note.and_then(Path::parent).unwrap_or(root);
        match note_path(&address).and_then(|path| linked(root, folder, &path)) {
            Some(place) => self.open(&place),
            None => Vec::new(),
        }
    }

    fn open(&mut self, place: &Path) -> Vec<Effect> {
        match self.desk.open(place) {
            Ok(Opened::Already) => vec![self.tabs()],
            Ok(Opened::In(id)) => {
                let text = self.text_of(id).unwrap_or_default();
                self.tabs_and(Some(Reply::Opened { id, text }))
            }
            Err(error) => vec![Effect::Tell(Reply::NotOpened {
                path: self.way_to(place).unwrap_or_default(),
                reason: match error {
                    OpenError::Unreadable(error) => Some(error.to_string()),
                    OpenError::NotText => None,
                },
            })],
        }
    }

    fn moved(&mut self, from: String, moved: Result<Moved, Refusal>) -> Vec<Effect> {
        match moved {
            Ok(Moved { path, orphans }) => self.changed(Reply::Moved { from, to: path }, &orphans),
            Err(refusal) => vec![refused(refusal)],
        }
    }

    /// Tells what was done, then how everything is after it. The notes of the
    /// tabs `orphans` lost their file.
    fn changed(&mut self, done: Reply, orphans: &[u64]) -> Vec<Effect> {
        let mut effects = vec![Effect::Tell(done)];
        effects.extend(self.refresh());
        effects.extend(self.tabs_and_disk(orphans));
        effects
    }

    /// Looks at the notes folder again, and gives the tree when it changed.
    fn refresh(&mut self) -> Vec<Effect> {
        let tree = self.desk.tree();
        if tree == self.tree {
            return Vec::new();
        }
        self.tree = tree;
        vec![self.whole_tree()]
    }

    fn whole_tree(&self) -> Effect {
        let view = |entry: &Entry| {
            let name = entry.path.rsplit('/').next().unwrap_or_default();
            let name = if entry.folder {
                name
            } else {
                note_name(name).unwrap_or(name)
            };
            EntryView {
                path: entry.path.clone(),
                name: name.to_owned(),
                folder: entry.folder,
                others: entry.others,
                locked: within(self.desk.folder(), &entry.path)
                    .is_some_and(|place| self.desk.locked().contains(&place)),
            }
        };
        Effect::Tell(Reply::Tree {
            folder: shortened(self.desk.folder(), &self.home),
            entries: self.tree.iter().map(view).collect(),
        })
    }

    fn tabs_and_disk(&self, ids: &[u64]) -> Vec<Effect> {
        self.tabs_and(ids.iter().filter_map(|&id| self.on_disk(id)))
    }

    fn way_to(&self, place: &Path) -> Option<String> {
        relative(self.desk.folder(), place)
    }

    /// The folder of the note at `place`, as [`TabView::folder`] has it.
    fn folder_of(&self, place: &Path) -> String {
        let folder = place.parent().unwrap_or(place);
        self.way_to(folder)
            .unwrap_or_else(|| shortened(folder, &self.home))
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
        let view = |tab: &Tab<OpenNote>| {
            let note = &tab.content;
            let locked = self.desk.is_locked(note);
            TabView {
                id: tab.id(),
                name: self.desk.name_of(note),
                path: note.path().and_then(|path| self.way_to(path)),
                folder: note
                    .path()
                    .map(|path| self.folder_of(path))
                    .unwrap_or_default(),
                modified: note.modified,
                locked,
                hidden: locked && !note.revealed,
                notice: note.notice(),
            }
        };
        Effect::Tell(Reply::Tabs {
            active: tabs.active().id(),
            tabs: tabs.iter().map(view).collect(),
        })
    }

    fn text_of(&self, id: u64) -> Option<String> {
        let note = self.desk.tabs().get(id)?;
        note.saved_text().map(str::to_owned)
    }

    fn load(&self, id: u64) -> Option<Reply> {
        let text = self.text_of(id)?;
        Some(Reply::Load { id, text })
    }

    fn on_disk(&self, id: u64) -> Option<Reply> {
        self.desk.tabs().get(id)?;
        let text = self.text_of(id);
        Some(Reply::OnDisk { id, text })
    }
}

fn refused(refusal: Refusal) -> Effect {
    Effect::Tell(match refusal {
        Refusal::Name(error) => Reply::BadName {
            why: match error {
                NameError::Empty => "empty",
                NameError::Hidden => "hidden",
                NameError::Slash => "slash",
            },
        },
        Refusal::Taken { name, folder } => Reply::Taken { name, folder },
        Refusal::Failed(error) => Reply::Refused {
            reason: error.to_string(),
        },
    })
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
    use crate::application::state::ManagerView;
    use crate::application::test_support::{Kept, Memory};
    use crate::presentation::ipc::Text;

    const PATH: &str = "/notes/Untitled.md";

    type Test<'a> = Session<&'a Memory, &'a Kept<Settings>, &'a Kept<State>>;

    fn new_session<'a>(store: &'a Memory, folder: Option<&str>) -> Test<'a> {
        let settings = Settings {
            folder: folder.map(PathBuf::from),
            ..Settings::default()
        };
        session_with(store, settings, State::default())
    }

    fn session_with(store: &Memory, settings: Settings, state: State) -> Test<'_> {
        let kept: &Kept<Settings> = Box::leak(Box::default());
        *kept.value.borrow_mut() = settings;
        let memory: &Kept<State> = Box::leak(Box::default());
        *memory.value.borrow_mut() = state;
        let desk = Desk::new(store, "/home/ana/Notes".into(), "Untitled".to_owned());
        Session::new(desk, kept, memory, Language::EnUs, "/home/ana".into())
    }

    /// A session with the notes in `/notes`.
    fn session(store: &Memory) -> Test<'_> {
        store.create_folder_at("/notes");
        new_session(store, Some("/notes"))
    }

    /// The effect that draws the tree: each path, with a `/` after a folder's.
    fn tree(paths: &[&str]) -> Effect {
        let view = |path: &&str| {
            let folder = path.ends_with('/');
            let path = path.trim_end_matches('/');
            let name = path.rsplit('/').next().unwrap();
            EntryView {
                path: path.to_owned(),
                name: name.trim_end_matches(".md").to_owned(),
                folder,
                others: false,
                locked: false,
            }
        };
        Effect::Tell(Reply::Tree {
            folder: "/notes".to_owned(),
            entries: paths.iter().map(view).collect(),
        })
    }

    fn open(path: &str) -> Message {
        Message::OpenNote {
            path: path.to_owned(),
        }
    }

    fn rename(path: &str, name: &str, replace: bool) -> Message {
        Message::Rename {
            path: path.to_owned(),
            name: name.to_owned(),
            replace,
        }
    }

    fn opened(id: u64, text: &str) -> Effect {
        Effect::Tell(Reply::Opened {
            id,
            text: text.to_owned(),
        })
    }

    /// A session with one note, saved with the text "a".
    fn saved(store: &Memory) -> Test<'_> {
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
    /// A name other than "Untitled" is of a note with a file, and is its path.
    fn tabs(active: u64, tabs: &[(u64, &str, bool, Option<&'static str>)]) -> Effect {
        let view = |&(id, name, modified, notice): &(u64, &str, bool, Option<&'static str>)| {
            let file = name.rsplit('/').next().unwrap();
            TabView {
                id,
                name: file.trim_end_matches(".md").to_owned(),
                path: (name != "Untitled").then(|| name.to_owned()),
                folder: name
                    .rsplit_once('/')
                    .map_or("", |(folder, _)| folder)
                    .to_owned(),
                modified,
                locked: false,
                hidden: false,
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

    fn settings(language: Language, theme: Theme, strings: Option<Language>) -> Effect {
        Effect::Tell(Reply::Settings {
            language,
            theme,
            helix: false,
            strings: strings.map(|language| Strings::new(language).texts().clone()),
        })
    }

    fn restored(wide: bool, manager: ManagerView, tabs: &[(u64, View)]) -> Effect {
        let tabs = tabs.iter().map(|&(id, view)| TabRead { id, view });
        Effect::Tell(Reply::Restored {
            wide,
            manager,
            tabs: tabs.collect(),
        })
    }

    fn remember(wide: bool, manager: ManagerView, tabs: &[(u64, View)]) -> Message {
        let tabs = tabs.iter().map(|&(id, view)| TabRead { id, view });
        Message::Remember {
            wide,
            manager,
            tabs: tabs.collect(),
        }
    }

    /// A way of reading a note, `n` like no other.
    fn view(n: i32) -> View {
        View {
            zoom: n,
            ..View::default()
        }
    }

    fn kept(path: &str, shown: bool, view: View) -> KeptTab {
        KeptTab {
            path: path.into(),
            shown,
            view,
        }
    }

    fn change(session: &mut Test<'_>) -> Vec<Effect> {
        session.look(&[PathBuf::from(PATH)])
    }

    #[test]
    fn it_starts_with_a_new_note() {
        let store = Memory::default();
        assert_eq!(
            session(&store).receive(Message::Ready),
            [
                settings(Language::EnUs, Theme::System, None),
                tree(&[]),
                restored(false, ManagerView::default(), &[]),
                tabs(1, &[(1, "Untitled", false, None)]),
                Effect::Reveal
            ]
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
                tree(&["Untitled.md"]),
                tabs(1, &[(1, "Untitled.md", false, None)]),
                Effect::Tell(Reply::Saved { id: 1 })
            ]
        );
        assert_eq!(store.get(PATH).unwrap(), b"a");
        assert_eq!(
            session.watched().files,
            BTreeSet::from([PathBuf::from(PATH)])
        );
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
                tabs(1, &[(1, "Untitled.md", false, Some("changed"))]),
                on_disk(1, Some("a"))
            ]
        );
        assert_eq!(
            session.receive(save(1, "c")),
            [
                tabs(1, &[(1, "Untitled.md", false, Some("changed"))]),
                Effect::Tell(Reply::NotSaved {
                    id: 1,
                    reason: None
                })
            ]
        );
        assert_eq!(
            session.receive(Message::Reload { id: 1 }),
            [
                tabs(1, &[(1, "Untitled.md", false, None)]),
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
                tabs(1, &[(1, "Untitled.md", false, None)]),
                on_disk(1, Some("b"))
            ]
        );
        store.remove(PATH);
        assert_eq!(
            change(&mut session),
            [
                tabs(1, &[(1, "Untitled.md", false, Some("gone"))]),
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
                tabs(1, &[(1, "Untitled.md", false, Some("changed"))]),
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
        let both = |name| [(1, "Untitled.md", false, None), (2, name, true, None)];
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

    #[test]
    fn the_first_run_asks_where_to_keep_the_notes() {
        let store = Memory::default();
        let mut session = new_session(&store, None);
        let welcome = Effect::Tell(Reply::Welcome {
            folder: "~/Notes".to_owned(),
        });
        assert_eq!(
            session.receive(Message::Ready)[1..],
            [welcome, Effect::Reveal]
        );
        assert_eq!(session.receive(Message::NewTab), [], "nothing before that");
        assert_eq!(session.watched(), Watched::default());

        let choose = |folder: &str| Message::UseFolder {
            folder: folder.to_owned(),
        };
        let refused = |reason: Option<&str>| {
            Effect::Tell(Reply::NoFolder {
                reason: reason.map(str::to_owned),
            })
        };
        assert_eq!(session.receive(choose("Notes")), [refused(None)]);
        session.settings.refuses.set(true);
        assert_eq!(
            session.receive(choose("~/Notes")),
            [refused(Some("permission denied"))]
        );
        assert_eq!(session.receive(Message::NewTab), [], "still not chosen");
        session.settings.refuses.set(false);
        store.put("/home/ana/Notes/a.md", b"");
        let Effect::Tell(Reply::Tree { folder, entries }) =
            session.receive(choose(" ~/Notes ")).remove(0)
        else {
            panic!("the tree comes first");
        };
        assert_eq!((folder.as_str(), entries.len()), ("~/Notes", 1));
        assert_eq!(
            session.settings.load().folder.as_deref(),
            Some(Path::new("/home/ana/Notes"))
        );
        assert_eq!(session.receive(Message::NewTab).len(), 1);
    }

    #[test]
    fn a_folder_that_is_gone_is_asked_about_again() {
        let store = Memory::default();
        let mut session = new_session(&store, Some("/media/x/Notes"));
        assert_eq!(
            session.receive(Message::Ready)[1],
            Effect::Tell(Reply::Welcome {
                folder: "/media/x/Notes".to_owned()
            })
        );
    }

    #[test]
    fn everything_comes_back_as_it_was() {
        let store = Memory::default();
        for name in ["a", "b", "c"] {
            store.put(&format!("/notes/{name}.md"), name.as_bytes());
        }
        store.put("/other/d.md", b"d");
        let manager = ManagerView {
            open: true,
            ..ManagerView::default()
        };
        let window = Geometry {
            width: 900,
            height: 700,
            maximized: false,
        };
        let state = State {
            window: Some(window),
            wide: true,
            locked: BTreeSet::new(),
            manager: manager.clone(),
            tabs: vec![
                kept("/notes/b.md", false, view(1)),
                kept("/notes/gone.md", false, view(2)),
                kept("/notes/a.md", true, view(3)),
                kept("/other/d.md", false, view(4)),
            ],
        };
        let folder = Some("/notes".into());
        let in_notes = Settings {
            folder,
            ..Settings::default()
        };
        store.create_folder_at("/notes");
        let mut session = session_with(&store, in_notes, state);
        assert_eq!(session.window(), Some(window));
        let effects = session.receive(Message::Ready);
        assert_eq!(
            effects[2..6],
            [
                opened(1, "b"),
                opened(2, "a"),
                opened(3, "d"),
                restored(true, manager, &[(1, view(1)), (2, view(3)), (3, view(4))]),
            ]
        );
        let Effect::Tell(Reply::Tabs { active, tabs }) = &effects[6] else {
            panic!("{effects:?}");
        };
        assert_eq!(*active, 2);
        assert_eq!(
            (tabs[2].path.as_deref(), &*tabs[2].folder),
            (None, "/other")
        );
        let now = session.memory.load();
        assert_eq!(
            now.tabs,
            [
                kept("/notes/b.md", false, view(1)),
                kept("/notes/a.md", true, view(3)),
                kept("/other/d.md", false, view(4)),
            ],
            "the one that is gone is forgotten"
        );
    }

    #[test]
    fn how_everything_is_gets_kept_as_it_changes() {
        let store = Memory::default();
        let mut session = session(&store);
        let manager = ManagerView {
            scroll: 9,
            ..ManagerView::default()
        };
        session.receive(remember(false, manager.clone(), &[]));
        assert_eq!(session.memory.writes.get(), 0, "nothing was shown yet");
        session.receive(Message::Ready);
        session.receive(Message::NewTab);
        assert_eq!(session.memory.writes.get(), 0, "new notes are not kept");
        session.receive(save(1, "a"));
        assert_eq!(session.memory.writes.get(), 1);
        let window = Geometry {
            width: 900,
            height: 700,
            maximized: true,
        };
        session.resized(window);
        let told = session.receive(remember(
            true,
            manager.clone(),
            &[(1, view(4)), (2, view(5))],
        ));
        assert_eq!(told, []);
        assert_eq!(
            session.memory.load(),
            State {
                window: Some(window),
                wide: true,
                locked: BTreeSet::new(),
                manager,
                tabs: vec![kept(PATH, false, view(4))],
            }
        );
        session.receive(modified(2));
        assert_eq!(session.memory.writes.get(), 2, "no tab changed");
        session.receive(Message::SelectTab { id: 1 });
        assert_eq!(session.memory.load().tabs, [kept(PATH, true, view(4))]);
        session.receive(Message::CloseTab { id: 1 });
        assert_eq!(session.memory.load().tabs, []);
    }

    #[test]
    fn a_language_or_a_theme_is_used_at_once() {
        let store = Memory::default();
        let mut session = new_session(&store, None);
        let set = |language, theme| Message::Settings {
            language,
            theme,
            helix: None,
        };
        assert_eq!(session.theme(), Theme::System);
        assert_eq!(
            session.receive(set(None, Some(Theme::SerenoDark))),
            [settings(Language::EnUs, Theme::SerenoDark, None)],
            "before the folder is chosen too"
        );
        assert_eq!(session.settings.load().language, None);
        session.receive(Message::UseFolder {
            folder: "/notes".to_owned(),
        });
        let effects = session.receive(set(Some(Language::PtBr), None));
        let texts = Some(Language::PtBr);
        assert_eq!(
            effects[0],
            settings(Language::PtBr, Theme::SerenoDark, texts)
        );
        assert!(
            matches!(&effects[1..], [Effect::Tell(Reply::Tabs { tabs, .. })]
                if tabs[0].name == "Sem título")
        );
        assert_eq!(session.language(), Language::PtBr);
        assert_eq!(session.theme(), Theme::SerenoDark);
        assert_eq!(
            session.settings.load(),
            Settings {
                folder: Some("/notes".into()),
                language: Some(Language::PtBr),
                theme: Theme::SerenoDark,
                helix: false,
            }
        );
    }

    #[test]
    fn the_keys_of_helix_are_a_choice_that_stays() {
        let store = Memory::default();
        let mut session = new_session(&store, None);
        let set = |helix| Message::Settings {
            language: None,
            theme: None,
            helix,
        };
        let told = |helix| {
            Effect::Tell(Reply::Settings {
                language: Language::EnUs,
                theme: Theme::System,
                helix,
                strings: None,
            })
        };
        assert_eq!(session.receive(Message::Ready)[0], told(false));
        assert_eq!(session.receive(set(Some(true)))[0], told(true));
        assert!(session.settings.load().helix);
        assert_eq!(session.receive(set(None))[0], told(true));
        assert_eq!(session.receive(Message::Ready)[0], told(true));
        assert_eq!(session.receive(set(Some(false)))[0], told(false));
    }

    #[test]
    fn it_starts_in_the_language_chosen() {
        let store = Memory::default();
        store.create_folder_at("/notes");
        let chosen = Settings {
            folder: Some("/notes".into()),
            language: Some(Language::PtBr),
            theme: Theme::SerenoLight,
            helix: false,
        };
        let mut session = session_with(&store, chosen, State::default());
        assert_eq!(session.language(), Language::PtBr);
        assert_eq!(
            session.receive(Message::Ready)[0],
            settings(Language::PtBr, Theme::SerenoLight, None)
        );
        session.receive(save(1, "a"));
        assert_eq!(store.get("/notes/Sem título.md").unwrap(), b"a");
    }

    #[test]
    fn the_folder_can_change_with_notes_open() {
        let store = Memory::default();
        let mut session = started(&store);
        session.receive(open("b/c.md"));
        store.put("/home/ana/More/x.md", b"x");
        let effects = session.receive(Message::UseFolder {
            folder: "~/More".to_owned(),
        });
        let [
            Effect::Tell(Reply::Tree { folder, entries }),
            Effect::Tell(Reply::Tabs { tabs, .. }),
        ] = &effects[..]
        else {
            panic!("{effects:?}");
        };
        assert_eq!((&**folder, entries.len()), ("~/More", 1));
        assert_eq!(tabs[0].path, None);
        assert_eq!(tabs[0].folder, "/notes/b");
    }

    /// A session told of a tree with `a.md` and `b/c.md`.
    fn started(store: &Memory) -> Test<'_> {
        store.put("/notes/a.md", b"a");
        store.put("/notes/b/c.md", b"c");
        let mut session = session(store);
        assert_eq!(
            session.receive(Message::Ready)[1],
            tree(&["a.md", "b/", "b/c.md"])
        );
        session
    }

    #[test]
    fn notes_are_opened_once() {
        let store = Memory::default();
        let mut session = started(&store);
        let (a, c) = ((1, "a.md", false, None), (2, "b/c.md", false, None));
        assert_eq!(
            session.receive(open("a.md")),
            [tabs(1, &[a]), opened(1, "a")]
        );
        assert_eq!(
            session.receive(open("b/c.md")),
            [tabs(2, &[a, c]), opened(2, "c")]
        );
        assert_eq!(session.receive(open("a.md")), [tabs(1, &[a, c])]);
        assert_eq!(session.receive(open("../a.md")), []);
    }

    #[test]
    fn a_note_that_cannot_be_opened_says_why() {
        let store = Memory::default();
        let mut session = started(&store);
        store.put("/notes/a.md", b"\xff");
        let not_opened = |path: &str, reason: Option<&str>| {
            Effect::Tell(Reply::NotOpened {
                path: path.to_owned(),
                reason: reason.map(str::to_owned),
            })
        };
        assert_eq!(session.receive(open("a.md")), [not_opened("a.md", None)]);
        assert_eq!(
            session.receive(open("d.md")),
            [not_opened("d.md", Some("entity not found"))]
        );
    }

    #[test]
    fn links_to_other_notes_open_them() {
        let store = Memory::default();
        let mut session = started(&store);
        let mut follow = |address: &str| {
            session.receive(Message::OpenLink {
                address: address.to_owned(),
            })
        };
        let c = (1, "b/c.md", false, None);
        assert_eq!(
            follow("b/c.md#part"),
            [tabs(1, &[c]), opened(1, "c")],
            "from the notes folder, in a new note"
        );
        assert_eq!(
            follow("../a.md"),
            [tabs(2, &[c, (2, "a.md", false, None)]), opened(2, "a")],
            "from the folder of the note"
        );
        assert_eq!(follow("../../x.md"), []);
        assert_eq!(follow("photo.png"), []);
    }

    #[test]
    fn a_note_is_previewed_without_a_tab() {
        let store = Memory::default();
        let mut session = started(&store);
        let mut preview = |path: &str| {
            session.receive(Message::Preview {
                path: path.to_owned(),
            })
        };
        let shown = |path: &str, text: Option<&str>| {
            [Effect::Tell(Reply::Preview {
                path: path.to_owned(),
                text: text.map(str::to_owned),
            })]
        };
        assert_eq!(preview("a.md"), shown("a.md", Some("a")));
        assert_eq!(preview("x.md"), shown("x.md", None));
    }

    #[test]
    fn what_is_created_shows_in_the_tree() {
        let store = Memory::default();
        let mut session = started(&store);
        let mut create = |name: &str, folder| {
            session.receive(Message::Create {
                parent: "b".to_owned(),
                name: name.to_owned(),
                folder,
            })
        };
        let created = |path: &str| {
            Effect::Tell(Reply::Created {
                path: path.to_owned(),
            })
        };
        let new = tabs(1, &[(1, "Untitled", false, None)]);
        assert_eq!(
            create("d", false),
            [
                created("b/d.md"),
                tree(&["a.md", "b/", "b/c.md", "b/d.md"]),
                new.clone()
            ]
        );
        assert_eq!(
            create("e", true),
            [
                created("b/e"),
                tree(&["a.md", "b/", "b/c.md", "b/d.md", "b/e/"]),
                new
            ]
        );
        assert_eq!(
            create("e", true),
            [Effect::Tell(Reply::Taken {
                name: "e".to_owned(),
                folder: true
            })]
        );
        for (name, why) in [("", "empty"), (".x", "hidden"), ("x/y", "slash")] {
            assert_eq!(create(name, false), [Effect::Tell(Reply::BadName { why })]);
        }
    }

    #[test]
    fn open_notes_follow_what_is_renamed_and_moved() {
        let store = Memory::default();
        let mut session = started(&store);
        session.receive(open("b/c.md"));
        let moved = |from: &str, to: &str| {
            Effect::Tell(Reply::Moved {
                from: from.to_owned(),
                to: to.to_owned(),
            })
        };
        assert_eq!(
            session.receive(rename("b", "z", false)),
            [
                moved("b", "z"),
                tree(&["a.md", "z/", "z/c.md"]),
                tabs(1, &[(1, "z/c.md", false, None)])
            ]
        );
        let folders = ["/notes", "/notes/z"].map(PathBuf::from);
        assert_eq!(session.watched().folders, BTreeSet::from(folders));
        assert_eq!(
            session.receive(Message::Move {
                path: "z/c.md".to_owned(),
                parent: String::new(),
                replace: false
            }),
            [
                moved("z/c.md", "c.md"),
                tree(&["a.md", "c.md", "z/"]),
                tabs(1, &[(1, "c.md", false, None)])
            ]
        );
        assert_eq!(
            session.receive(rename("a.md", "c", false)),
            [Effect::Tell(Reply::Taken {
                name: "c".to_owned(),
                folder: false
            })]
        );
        session.receive(modified(1));
        assert_eq!(
            session.receive(rename("a.md", "c", true)),
            [
                moved("a.md", "c.md"),
                tree(&["c.md", "z/"]),
                tabs(1, &[(1, "Untitled", true, None)]),
                on_disk(1, None)
            ],
            "the note replaced is only in its tab"
        );
    }

    #[test]
    fn deleting_closes_the_tab_or_says_the_file_is_gone() {
        let store = Memory::default();
        let mut session = started(&store);
        session.receive(open("a.md"));
        session.receive(open("b/c.md"));
        session.receive(modified(2));
        let delete = |path: &str| Message::Delete {
            path: path.to_owned(),
        };
        let c = |notice| (2, "b/c.md", true, notice);
        assert_eq!(
            session.receive(delete("a.md")),
            [tree(&["b/", "b/c.md"]), tabs(2, &[c(None)])]
        );
        assert_eq!(
            session.receive(delete("b")),
            [tree(&[]), tabs(2, &[c(Some("gone"))]), on_disk(2, None)]
        );
        assert_eq!(
            session.receive(delete("b")),
            [Effect::Tell(Reply::Refused {
                reason: "entity not found".to_owned()
            })]
        );
    }

    #[test]
    fn what_changes_in_the_folder_shows_by_itself() {
        let store = Memory::default();
        let mut session = started(&store);
        store.put("/notes/b/d.md", b"");
        let changed = tree(&["a.md", "b/", "b/c.md", "b/d.md"]);
        assert_eq!(session.look(&["/other".into()]), []);
        assert_eq!(session.look(&["/notes/b".into()]), [changed]);
        assert_eq!(session.look(&["/notes/b".into()]), [], "told once");
        session.receive(open("a.md"));
        store.remove("/notes/a.md");
        assert_eq!(
            session.look_at_all(),
            [
                tree(&["b/", "b/c.md", "b/d.md"]),
                tabs(1, &[(1, "a.md", false, Some("gone"))]),
                on_disk(1, None)
            ]
        );
    }

    fn lock(path: &str, locked: bool) -> Message {
        Message::Lock {
            path: path.to_owned(),
            locked,
        }
    }

    /// The paths locked in the tree told, and the tabs with a lock, each with
    /// a `*` when its note is hidden.
    fn locks(effects: &[Effect]) -> (Vec<&str>, Vec<String>) {
        let mut found = (Vec::new(), Vec::new());
        for effect in effects {
            match effect {
                Effect::Tell(Reply::Tree { entries, .. }) => {
                    let locked = entries.iter().filter(|entry| entry.locked);
                    found.0.extend(locked.map(|entry| entry.path.as_str()));
                }
                Effect::Tell(Reply::Tabs { tabs, .. }) => {
                    for tab in tabs.iter().filter(|tab| tab.locked || tab.hidden) {
                        let star = if tab.hidden { "*" } else { "" };
                        found.1.push(tab.name.clone() + star);
                    }
                }
                _ => {}
            }
        }
        found
    }

    #[test]
    fn a_locked_note_is_hidden_until_asked_for() {
        let store = Memory::default();
        store.put("/notes/a.md", b"a");
        store.put("/notes/b.md", b"b");
        let mut session = session(&store);
        session.receive(Message::Ready);
        session.receive(open("a.md"));
        let effects = session.receive(lock("a.md", true));
        assert_eq!(locks(&effects), (vec!["a.md"], vec!["a*".to_owned()]));
        let effects = session.receive(Message::Reveal { id: 1 });
        assert_eq!(locks(&effects).1, ["a"]);
        let effects = session.receive(open("b.md"));
        assert_eq!(locks(&effects).1, ["a"], "still shown from another tab");
        session.receive(Message::CloseTab { id: 1 });
        let effects = session.receive(open("a.md"));
        assert_eq!(locks(&effects).1, ["a*"], "hidden in a new tab");
        let effects = session.receive(lock("a.md", false));
        assert_eq!(locks(&effects), (vec![], vec![]));
        let effects = session.receive(lock("../a.md", true));
        assert_eq!(locks(&effects), (vec![], vec![]), "outside the folder");
    }

    #[test]
    fn locks_are_there_the_next_time() {
        let store = Memory::default();
        store.put("/notes/a.md", b"a");
        store.create_folder_at("/notes");
        let mut session = session(&store);
        session.receive(Message::Ready);
        session.receive(lock("a.md", true));
        let state = session.memory.load();
        assert_eq!(state.locked, BTreeSet::from(["/notes/a.md".into()]));
        let settings = Settings {
            folder: Some("/notes".into()),
            ..Settings::default()
        };
        let mut session = session_with(&store, settings, state);
        let effects = session.receive(Message::Ready);
        assert_eq!(locks(&effects).0, ["a.md"]);
        session.receive(lock("a.md", false));
        assert_eq!(session.memory.load().locked, BTreeSet::new());
    }
}
