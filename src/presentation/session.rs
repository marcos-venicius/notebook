//! What each message of the page, and each change on disk, leads to. The
//! window only carries it out.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::i18n::Strings;
use super::ipc::{Conflict, EntryView, Errand, Message, Named, Reply, TabRead, TabView};
use super::protocol::Places;
use crate::application::cloud::{News, Order, Standing, Why};
use crate::application::desk::{Choice, Closed, Closing, Desk, Opened};
use crate::application::drive::Trouble;
use crate::application::images::{NotBrought, NotCleaned};
use crate::application::manager::{Entry, Moved, Refusal};
use crate::application::notes::{Elsewhere, OpenError, OpenNote, SaveError};
use crate::application::ports::{Archive, ArchiveError, NoteStore, Store};
use crate::application::settings::{Language, LanguageChoice, Settings, Theme};
use crate::application::state::{Geometry, KeptTab, State, View};
use crate::application::syncing::{Scope, Shift, Synced};
use crate::application::transfer::{Keep, Profile, inspect};
use crate::domain::images::file_of;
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
    /// Ask for the file to export to.
    PickExport,
    /// Ask for the file to import.
    PickImport,
    /// Read the images that were copied.
    ReadClipboard(Errand),
    /// Ask for image files.
    PickImages(Errand),
    /// Get the image at this address of the internet.
    Download(String, Errand),
    /// Have this done about the user's Google account (FR-77).
    Cloud(Order),
    /// Hide the window, and close Notebook in a few seconds or once told to
    /// (FR-80).
    Linger,
    /// Close Notebook.
    Exit,
}

/// How the sync stands (FR-77).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sync {
    /// This Notebook was built with none.
    Absent,
    /// It has no account, or needs it signed in again.
    Out,
    /// The user is signing in.
    Waiting,
    /// The user is to say whether who signed in is the right account.
    Asking,
    /// The user gave up, which the sign-in is still to say.
    Leaving,
    /// It has the account. The sign-in may not hold the next time.
    In { kept: bool },
}

/// What to be told of when it changes on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watched {
    /// The files of the open notes, for their content.
    pub files: BTreeSet<PathBuf>,
    /// The notes folder and those in it, for what they hold.
    pub folders: BTreeSet<PathBuf>,
}

/// An export that waits for the user to say what to do with its conflicts.
#[derive(Debug)]
struct Arriving {
    from: PathBuf,
    profile: Profile,
}

/// The open notes and the manager, driven by the page.
#[derive(Debug)]
pub struct Session<S, C, M, A> {
    desk: Desk<S>,
    settings: C,
    memory: M,
    archive: A,
    /// The notes folder that the user wrote when asking to import on the first
    /// run.
    proposed: String,
    arriving: Option<Arriving>,
    /// The language on screen.
    language: Language,
    /// The system's language, or the one used in its place.
    system: Language,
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
    sync: Sync,
    /// The email of who signed in and is not accepted yet.
    guest: Option<String>,
    outgoing: Outgoing,
    /// The notes in tabs that the sync was told of.
    open: BTreeSet<String>,
    /// How many times a sync told where notes went, or which are private.
    shifts: usize,
    /// What waits for Drive to be looked at: whether it is to clean images, or
    /// only to find them (FR-80).
    cleaning: Option<bool>,
}

/// What is still to go to Drive.
#[derive(Debug, Default)]
struct Outgoing {
    /// Whether something here is not there yet.
    unsent: bool,
    /// Whether the user closed Notebook, which waits for it.
    leaving: bool,
}

impl<S: NoteStore, C: Store<Settings>, M: Store<State>, A: Archive> Session<S, C, M, A> {
    /// A session over `desk`, in the language of the `settings` or, when they
    /// say none, in the `system`'s. The notes go to the folder in the `settings`
    /// or, when there is none or it is no longer there, where the user says,
    /// which `desk` proposes. `memory` holds how everything was, and `archive`
    /// reads and writes exports.
    #[must_use]
    pub fn new(
        mut desk: Desk<S>,
        settings: C,
        memory: M,
        archive: A,
        system: Language,
        home: PathBuf,
    ) -> Self {
        let kept = settings.load();
        let settled = kept.folder.is_some_and(|folder| desk.return_to(folder));
        let language = kept.language.unwrap_or(system);
        desk.call_new(Strings::new(language).text("note.untitled").to_owned());
        let state = memory.load();
        desk.keep_locked(state.locked.clone());
        Self {
            desk,
            settings,
            state,
            memory,
            archive,
            proposed: String::new(),
            arriving: None,
            language,
            system,
            home,
            settled,
            tree: Vec::new(),
            views: HashMap::new(),
            restored: false,
            sync: Sync::Absent,
            guest: None,
            open: BTreeSet::new(),
            shifts: 0,
            outgoing: Outgoing::default(),
            cleaning: None,
        }
    }

    /// Offers to sync the notes, which takes what Notebook is to Google.
    pub const fn offer_sync(&mut self) {
        self.sync = Sync::Out;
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

    /// Where the addresses of images are read from.
    #[must_use]
    pub fn places(&self) -> Places {
        Places {
            root: self.desk.folder().to_owned(),
            home: self.home.clone(),
        }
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
        let changes = matches!(
            message,
            Message::UseFolder { .. }
                | Message::Create { .. }
                | Message::Rename { .. }
                | Message::Move { .. }
                | Message::Delete { .. }
                | Message::Lock { .. }
                | Message::Save { .. }
                | Message::CloseAnswer {
                    choice: Choice::Save,
                    ..
                }
                | Message::CleanUnused { .. }
                | Message::ImportAnswer { .. }
        );
        let mut effects = match message {
            Message::Ready => {
                let mut effects = vec![self.told_settings(&self.settings.load(), None)];
                if self.settled {
                    effects.extend(self.start());
                } else {
                    let folder = shortened(self.desk.folder(), &self.home);
                    effects.push(Effect::Tell(Reply::Welcome { folder }));
                }
                effects.extend(self.start_sync());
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
            Message::Quit => self.close(),
            Message::Import { folder } => {
                self.proposed = folder.unwrap_or_default();
                vec![Effect::PickImport]
            }
            message if self.settled => self.act(message),
            _ => Vec::new(),
        };
        self.keep(false);
        if changes {
            effects.extend(self.order_sync(true));
        }
        effects.extend(self.mind_open());
        self.leave_after(effects)
    }

    /// Has the notes synced: in a moment when something changed here, which
    /// may change again, and now to look for what changed in Drive.
    fn order_sync(&mut self, changed: bool) -> Option<Effect> {
        if !self.settled || !matches!(self.sync, Sync::In { .. }) {
            return None;
        }
        self.outgoing.unsent |= changed;
        self.open = self.staying();
        Some(Effect::Cloud(Order::Sync {
            scope: Scope {
                account: self.state.account.clone().unwrap_or_default(),
                folder: self.desk.folder().to_owned(),
                open: self.open.clone(),
                private: self.desk.locked().clone(),
                seen: self.shifts,
            },
            soon: changed,
        }))
    }

    /// The notes in tabs that a sync leaves as they are, by path.
    fn staying(&self) -> BTreeSet<String> {
        let folder = self.desk.folder();
        let tabs = self.desk.tabs().iter().map(|tab| &tab.content);
        // One that the user asked for is not to be left as it is (FR-79).
        let staying = tabs.filter(|note| note.elsewhere() != Elsewhere::Coming);
        let paths = staying.filter_map(OpenNote::path);
        let inside = paths.filter_map(|path| path.strip_prefix(folder).ok()?.to_str());
        inside.map(str::to_owned).collect()
    }

    /// Tells the sync of a note that opened since it was last told: one on its
    /// way, or to be tried again, leaves it as it is too.
    fn mind_open(&mut self) -> Option<Effect> {
        let open = self.staying();
        if !matches!(self.sync, Sync::In { .. }) || open.is_subset(&self.open) {
            return None;
        }
        self.open.clone_from(&open);
        Some(Effect::Cloud(Order::Open(open)))
    }

    /// The `effects`, where closing waits for what is still to be sent.
    fn leave_after(&mut self, mut effects: Vec<Effect>) -> Vec<Effect> {
        if self.outgoing.unsent && effects.contains(&Effect::Exit) {
            effects.retain(|it| *it != Effect::Exit);
            effects.extend([Effect::Cloud(Order::Leave), Effect::Linger]);
            self.outgoing.leaving = true;
        }
        effects
    }

    /// Everything was sent, or there is no more time for it.
    #[must_use]
    pub fn leave(&self) -> Vec<Effect> {
        if self.outgoing.leaving {
            vec![Effect::Exit]
        } else {
            Vec::new()
        }
    }

    /// The user opened Notebook again before it closed.
    pub const fn stay(&mut self) {
        self.outgoing.leaving = false;
    }

    /// The window got the focus: something may have changed on disk or, on
    /// another computer, in Drive (FR-78).
    pub fn return_to(&mut self) -> Vec<Effect> {
        let mut effects = self.look_at_all();
        // What is still to be sent has its time.
        if !self.outgoing.unsent {
            effects.extend(self.order_sync(false));
        }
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
        language: Option<LanguageChoice>,
        theme: Option<Theme>,
        helix: Option<bool>,
    ) -> Vec<Effect> {
        let mut settings = self.settings.load();
        settings.language = language.map_or(settings.language, Into::into);
        settings.theme = theme.unwrap_or(settings.theme);
        settings.helix = helix.unwrap_or(settings.helix);
        // What cannot be written still holds until Notebook closes.
        self.settings.save(&settings).ok();
        let mut effects = Vec::new();
        let mut texts = None;
        if language.is_some() {
            self.language = settings.language.unwrap_or(self.system);
            let strings = Strings::new(self.language);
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
            chosen: settings.language.into(),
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
            message => self.act_on_images(message),
        }
    }

    fn act_on_images(&mut self, message: Message) -> Vec<Effect> {
        let errand = |id, at, address| Errand { id, at, address };
        match message {
            Message::PasteImages { id } => vec![Effect::ReadClipboard(errand(id, None, None))],
            Message::PickImages { id } => vec![Effect::PickImages(errand(id, None, None))],
            Message::DropImages { id, files, at } => {
                self.bring_files(errand(id, Some(at), None), &files)
            }
            Message::BringImage { id, address, at } => {
                let errand = errand(id, Some(at), Some(address.clone()));
                if is_web_address(&address) {
                    return vec![Effect::Download(address, errand)];
                }
                let root = self.desk.folder();
                let note = self.desk.tabs().get(id).and_then(OpenNote::path);
                let folder = note.and_then(Path::parent).unwrap_or(root);
                match file_of(root, folder, &address) {
                    Some(file) => self.bring_files(errand, &[file]),
                    None => Vec::new(),
                }
            }
            Message::LookFirst { clean } => self.look_first(clean),
            Message::CancelLook => {
                self.cleaning = None;
                Vec::new()
            }
            Message::FindUnused { texts } => {
                let found = self.desk.unused_images(&texts, self.has_account());
                vec![Effect::Tell(match found {
                    Ok(unused) => Reply::Unused {
                        count: unused.names.len(),
                        size: unused.size,
                        recent: unused.recent,
                    },
                    Err(why) => not_cleaned(why),
                })]
            }
            Message::CleanUnused { texts } => {
                let cleaned = self.desk.clean_images(&texts, self.has_account());
                vec![Effect::Tell(match cleaned {
                    Ok(count) => Reply::Cleaned { count },
                    Err(why) => not_cleaned(why),
                })]
            }
            Message::Connect if self.sync == Sync::Out => {
                self.sync = Sync::Waiting;
                vec![self.told_sync(None, None), Effect::Cloud(Order::Connect)]
            }
            Message::Accept if self.sync == Sync::Asking => {
                self.sync = Sync::Waiting;
                vec![Effect::Cloud(Order::Accept)]
            }
            Message::CancelConnect if matches!(self.sync, Sync::Waiting | Sync::Asking) => {
                self.sync = Sync::Leaving;
                vec![Effect::Cloud(Order::Cancel)]
            }
            Message::Disconnect if self.state.account.take().is_some() => {
                let mut effects = self.part();
                self.keep(true);
                effects.push(Effect::Cloud(Order::Disconnect));
                effects
            }
            message => self.act_on_tabs(message),
        }
    }

    /// What happened to the user's Google account (FR-77).
    pub fn hear(&mut self, news: News) -> Vec<Effect> {
        let mut problem = None;
        let mut reason = None;
        match news {
            News::SignInAt(address) => return vec![Effect::Browse(address)],
            // One disconnected meanwhile stays so.
            News::Access(here) => {
                if !here && matches!(self.sync, Sync::Out | Sync::In { .. }) {
                    return self.part();
                }
            }
            News::SignedIn(email) => {
                if self.sync != Sync::Waiting {
                    return Vec::new();
                }
                // The one that it was connected to needs no question.
                if self.state.account.as_ref() == Some(&email) {
                    return vec![Effect::Cloud(Order::Accept)];
                }
                self.sync = Sync::Asking;
                self.guest = Some(email);
            }
            // Accepted, and given up right after.
            News::Connected { .. } if self.sync == Sync::Leaving => {
                self.sync = Sync::Out;
                return vec![self.told_sync(None, None), Effect::Cloud(Order::Disconnect)];
            }
            News::Connected { email, kept } => {
                self.sync = Sync::In { kept };
                self.state.account = Some(email);
                self.keep(true);
                let mut effects = vec![self.told_sync(None, None)];
                effects.extend(self.order_sync(false));
                return effects;
            }
            News::Notes(standing) => return self.stand(standing),
            News::Synced(synced) => return self.compare(synced),
            News::Shifted(shift) => return self.shift(&shift),
            News::Left => return self.leave(),
            News::NotConnected(why) => {
                self.sync = Sync::Out;
                (problem, reason) = match why {
                    Why::GaveUp => (None, None),
                    Why::NoAccess => (Some("no_access"), None),
                    Why::Failed(reason) => (Some("failed"), Some(reason)),
                };
            }
            News::NotForgotten(said) => {
                problem = Some("not_forgotten");
                reason = Some(said);
            }
        }
        vec![self.told_sync(problem, reason)]
    }

    /// Whether the notes are in Drive too, even while it cannot be reached.
    fn has_account(&self) -> bool {
        self.sync != Sync::Absent && self.state.account.is_some()
    }

    /// Has Drive looked at before images are cleaned, when the notes are there.
    fn look_first(&mut self, clean: bool) -> Vec<Effect> {
        if !self.has_account() {
            return vec![Effect::Tell(Reply::Looked { clean })];
        }
        self.cleaning = Some(clean);
        match self.order_sync(false) {
            Some(order) => vec![Effect::Tell(Reply::Looking), order],
            None => self.not_looked(None).into_iter().collect(),
        }
    }

    /// Images are not cleaned, if they were about to be, for the note at `path`
    /// changed in Drive or, with none, that could not be looked at.
    fn not_looked(&mut self, path: Option<String>) -> Option<Effect> {
        self.cleaning.take()?;
        Some(Effect::Tell(Reply::NotCleaned {
            note: path,
            reason: None,
            drive: true,
        }))
    }

    /// There is no way to Drive any more.
    fn part(&mut self) -> Vec<Effect> {
        self.sync = Sync::Out;
        self.outgoing.unsent = false;
        self.desk.part();
        let mut effects = vec![self.told_sync(None, None), self.tabs()];
        effects.extend(self.look_at_all());
        effects.extend(self.not_looked(None));
        effects
    }

    /// The notes were synced: takes what came of it to the open ones (FR-79).
    fn compare(&mut self, synced: Synced) -> Vec<Effect> {
        // One disconnected meanwhile has nothing to say.
        if !matches!(self.sync, Sync::In { .. }) {
            return Vec::new();
        }
        let Synced { waiting, failed } = synced;
        let folder = self.desk.folder();
        let changed = waiting.iter().map(|path| folder.join(path)).collect();
        let arrived = self.desk.compare(&changed, failed.is_none());
        let mut effects = if let Some(why) = failed {
            self.stand(Standing::Stopped(Trouble::Failed(why)))
        } else {
            self.outgoing.unsent = false;
            let state = "same";
            vec![Effect::Tell(Reply::Standing {
                state,
                reason: None,
            })]
        };
        effects.push(self.tabs());
        if !arrived.is_empty() {
            for (id, taken) in arrived {
                effects.extend(self.taken(id, &taken).map(Effect::Tell));
            }
            effects.extend(self.refresh());
            // The copy of what was here is still to be sent.
            effects.extend(self.order_sync(true));
        }
        // What an open note has in Drive is not known here.
        if let Some(path) = waiting.into_iter().next() {
            effects.extend(self.not_looked(Some(path)));
        } else if let Some(clean) = self.cleaning.take() {
            effects.push(Effect::Tell(Reply::Looked { clean }));
        }
        effects
    }

    /// A sync is moving a note, and whether it is private goes on with it
    /// (FR-70), or brings that from another computer (FR-82).
    fn shift(&mut self, shift: &Shift) -> Vec<Effect> {
        self.shifts += 1;
        let changed = match shift {
            Shift::Follows { from, to } => self.desk.carry_lock(from, to),
            Shift::Gone(place) => self.desk.drop_lock(place),
            Shift::Private(place) | Shift::Public(place) => {
                let private = matches!(shift, Shift::Private(_));
                let changes = self.desk.locked().contains(place) != private;
                if changes {
                    self.desk.set_locked(place.clone(), private);
                }
                changes
            }
        };
        if !changed {
            return Vec::new();
        }
        // Kept at once: closing in the middle of a sync must not show a note.
        self.keep(true);
        vec![self.whole_tree(), self.tabs()]
    }

    /// What to tell of the note in tab `id`, `taken` from its file.
    fn taken(&self, id: u64, taken: &Result<(), OpenError>) -> Option<Reply> {
        match taken {
            Ok(()) => self.load(id).or_else(|| self.on_disk(id)),
            Err(_) => Some(Reply::NotText { id }),
        }
    }

    /// Has the note in tab `id` taken from Drive, once `text`, when it is not
    /// saved, is in its file: the sync keeps that as a copy (FR-79).
    fn take(&mut self, id: u64, text: Option<String>) -> Vec<Effect> {
        if !self.desk.is_behind(id) {
            return vec![self.tabs()];
        }
        let mut saved = None;
        if let Some(text) = text {
            if let Err(error) = self.desk.save(id, text) {
                return self.tabs_and(Some(not_saved(id, &error)));
            }
            self.outgoing.unsent = true;
            saved = Some(Reply::Saved { id });
        }
        self.desk.expect(id);
        let mut effects = self.refresh();
        effects.extend(self.tabs_and(saved));
        effects.extend(self.order_sync(false));
        effects
    }

    /// Says what keeps the notes here and in Drive from being the same.
    fn stand(&mut self, standing: Standing) -> Vec<Effect> {
        // One disconnected meanwhile has nothing to say.
        if !matches!(self.sync, Sync::In { .. }) {
            return Vec::new();
        }
        let (state, reason) = match standing {
            Standing::Sending => ("sending", None),
            Standing::Stopped(Trouble::Offline(_)) => ("offline", None),
            Standing::Stopped(Trouble::Full) => ("full", None),
            Standing::Stopped(Trouble::Failed(reason)) => ("stopped", Some(reason)),
            Standing::Stopped(Trouble::Busy | Trouble::SignedOut) => ("busy", None),
        };
        let mut effects = vec![Effect::Tell(Reply::Standing { state, reason })];
        if state != "sending" {
            effects.extend(self.not_looked(None));
        }
        effects
    }

    fn told_sync(&self, problem: Option<&'static str>, reason: Option<String>) -> Effect {
        let email = match self.sync {
            Sync::Asking => self.guest.clone(),
            _ => self.state.account.clone(),
        };
        Effect::Tell(Reply::Sync {
            state: match self.sync {
                Sync::Waiting | Sync::Leaving => "waiting",
                Sync::Asking => "asking",
                Sync::In { .. } => "on",
                Sync::Out if email.is_some() => "again",
                Sync::Out | Sync::Absent => "off",
            },
            email,
            kept: self.sync != Sync::In { kept: false },
            problem,
            reason,
        })
    }

    /// How the sync is when Notebook opens. An account is taken as signed in
    /// until the keyring says it is not, which may take as long as the user
    /// takes to unlock it.
    fn start_sync(&mut self) -> Vec<Effect> {
        if self.sync == Sync::Absent {
            return Vec::new();
        }
        if self.state.account.is_none() {
            return vec![self.told_sync(None, None)];
        }
        self.sync = Sync::In { kept: true };
        let mut effects = vec![self.told_sync(None, None), Effect::Cloud(Order::Look)];
        effects.extend(self.order_sync(false));
        effects
    }

    /// Brings in the image `files`, for `errand` (FR-86, FR-87).
    #[must_use]
    pub fn bring_files(&self, errand: Errand, files: &[PathBuf]) -> Vec<Effect> {
        brought(errand, self.desk.bring_files(files))
    }

    /// Brings in `images`, which came for `errand`, or says why they did not
    /// come. With none, there is nothing to say.
    #[must_use]
    pub fn bring(&self, errand: Errand, images: Result<Vec<Vec<u8>>, String>) -> Vec<Effect> {
        match images {
            Ok(images) if images.is_empty() => Vec::new(),
            Ok(images) => brought(errand, self.desk.bring_images(&images)),
            Err(reason) => vec![Effect::Tell(Reply::NotBrought {
                id: errand.id,
                reason: Some(reason),
            })],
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
            Message::Hide { id } => {
                if let Some(note) = self.desk.tabs_mut().get_mut(id) {
                    note.revealed = false;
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
            Message::CloseTab { id, which } => {
                let closed = self.desk.close(Closing::Tabs(id, which));
                return self.after(closed);
            }
            Message::Export => {
                let closed = self.desk.close(Closing::Export);
                return self.after(closed);
            }
            Message::ImportAnswer { choices } => {
                return match (self.arriving.take(), choices) {
                    (Some(arriving), Some(choices)) => self.bring_in(&arriving, &choices),
                    _ => Vec::new(),
                };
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
                let taken = self.desk.reload(id);
                return self.tabs_and(self.taken(id, &taken));
            }
            Message::Take { id, text } => return self.take(id, text),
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
        let effects = self.after(closed);
        self.leave_after(effects)
    }

    /// Exports to the file `to`, which the user picked (FR-75).
    pub fn export_to(&mut self, to: &Path) -> Vec<Effect> {
        let settings = self.settings.load();
        let profile = Profile {
            language: settings.language,
            theme: settings.theme,
            helix: settings.helix,
            wide: self.state.wide,
            ..Profile::default()
        };
        vec![Effect::Tell(
            match self.desk.export(&self.archive, to, profile) {
                Ok(()) => Reply::Exported {
                    path: shortened(to, &self.home),
                },
                Err(error) => Reply::NotExported {
                    reason: error.to_string(),
                },
            },
        )]
    }

    /// Imports the file `from`, which the user picked, or asks about its
    /// conflicts first (FR-76).
    pub fn import_from(&mut self, from: PathBuf) -> Vec<Effect> {
        let profile = match inspect(&self.archive, &from) {
            Ok(profile) => profile,
            Err(error) => return vec![not_imported(error)],
        };
        let mut effects = Vec::new();
        if !self.settled {
            let folder = std::mem::take(&mut self.proposed);
            effects = self.settle_in(&folder);
            if !self.settled {
                return effects;
            }
        }
        match self.desk.conflicts(&self.archive, &from) {
            Ok(files) if files.is_empty() => {
                let arriving = Arriving { from, profile };
                effects.extend(self.bring_in(&arriving, &HashMap::new()));
                self.keep(false);
                effects.extend(self.order_sync(true));
            }
            Ok(files) => {
                self.arriving = Some(Arriving { from, profile });
                let conflict = |path: String| Conflict {
                    name: note_name(&path).unwrap_or(&path).to_owned(),
                    path,
                };
                effects.push(Effect::Tell(Reply::Conflicts {
                    files: files.into_iter().map(conflict).collect(),
                }));
            }
            Err(error) => effects.push(not_imported(error)),
        }
        effects
    }

    /// Imports what is `arriving`, and shows everything as it then is.
    fn bring_in(&mut self, arriving: &Arriving, choices: &HashMap<String, Keep>) -> Vec<Effect> {
        let Arriving { from, profile } = arriving;
        let came = self
            .desk
            .import(&self.archive, from, &profile.locked, choices);
        // Also when it failed midway: some may be here already.
        self.tree = self.desk.tree();
        let mut effects = vec![self.whole_tree()];
        let files: Vec<PathBuf> = self.desk.files().into_iter().collect();
        let mut replies = Vec::new();
        for id in self.desk.look(&files) {
            let has_changes = self.desk.tabs().get(id).is_some_and(|it| it.modified);
            replies.extend(if !has_changes && self.desk.reload(id).is_ok() {
                self.load(id)
            } else {
                self.on_disk(id)
            });
        }
        effects.extend(self.tabs_and(replies));
        match came {
            Ok(count) => {
                self.state.wide = profile.wide;
                effects.extend(self.set(
                    Some(profile.language.into()),
                    Some(profile.theme),
                    Some(profile.helix),
                ));
                effects.push(Effect::Tell(Reply::Imported {
                    count,
                    wide: profile.wide,
                }));
            }
            Err(error) => effects.push(not_imported(error)),
        }
        effects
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
            Closed::Yes(Closing::Export) => vec![self.tabs(), Effect::PickExport],
            Closed::Yes(Closing::Tabs(..)) | Closed::No => vec![self.tabs()],
            Closed::Failed(id, error) => self.tabs_and(Some(not_saved(id, &error))),
            Closed::Ask(what, ids) => {
                let tabs = self.desk.tabs().iter();
                let notes = tabs.filter(|tab| ids.contains(&tab.id())).map(|tab| Named {
                    id: tab.id(),
                    name: self.desk.name_of(&tab.content),
                });
                vec![Effect::Tell(Reply::Closing {
                    exporting: what == Closing::Export,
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

fn brought(errand: Errand, names: Result<Vec<String>, NotBrought>) -> Vec<Effect> {
    let id = errand.id;
    vec![Effect::Tell(match names {
        Ok(names) => Reply::Brought { errand, names },
        Err(NotBrought::NotImage) => Reply::NotBrought { id, reason: None },
        Err(NotBrought::Failed(error)) => Reply::NotBrought {
            id,
            reason: Some(error.to_string()),
        },
    })]
}

fn not_cleaned(why: NotCleaned) -> Reply {
    let (note, reason) = match why {
        NotCleaned::Unread(path) => (Some(path), None),
        NotCleaned::Failed(error) => (None, Some(error.to_string())),
    };
    Reply::NotCleaned {
        note,
        reason,
        drive: false,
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

fn not_imported(error: ArchiveError) -> Effect {
    let (why, reason) = match error {
        ArchiveError::Foreign => ("foreign", None),
        ArchiveError::Newer => ("newer", None),
        ArchiveError::Failed(error) => ("failed", Some(error.to_string())),
    };
    Effect::Tell(Reply::NotImported { why, reason })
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
    use crate::application::test_support::{Kept, Memory, Parcel, Parcels};
    use crate::domain::tabs::Which;
    use crate::presentation::ipc::Text;

    const PATH: &str = "/notes/Untitled.md";

    type Test<'a> = Session<&'a Memory, &'a Kept<Settings>, &'a Kept<State>, &'a Parcels>;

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
        let parcels: &Parcels = Box::leak(Box::default());
        Session::new(
            desk,
            kept,
            memory,
            parcels,
            Language::EnUs,
            "/home/ana".into(),
        )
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

    /// The effect that draws the settings. In these tests en-US is the
    /// system's language, and pt-BR is on screen only when chosen.
    fn settings(language: Language, theme: Theme, strings: Option<Language>) -> Effect {
        let chosen = Some(language).filter(|&language| language != Language::EnUs);
        Effect::Tell(Reply::Settings {
            language,
            chosen: chosen.into(),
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

    fn close_tab(id: u64) -> Message {
        Message::CloseTab {
            id,
            which: Which::This,
        }
    }

    #[test]
    fn the_tabs_around_one_are_closed() {
        let store = Memory::default();
        let mut session = session(&store);
        session.receive(Message::NewTab);
        session.receive(Message::NewTab);
        let left = Message::CloseTab {
            id: 2,
            which: Which::Left,
        };
        let two = (2, "Untitled", false, None);
        let three = (3, "Untitled", false, None);
        assert_eq!(session.receive(left), [tabs(3, &[two, three])]);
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
        assert_eq!(session.receive(close_tab(1)), [tabs(2, &[two])]);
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
            exporting: false,
            notes: vec![Named {
                id: 2,
                name: "Untitled".to_owned(),
            }],
        })];
        assert_eq!(session.receive(close_tab(2)), asked);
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
            account: None,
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
                account: None,
                manager,
                tabs: vec![kept(PATH, false, view(4))],
            }
        );
        session.receive(modified(2));
        assert_eq!(session.memory.writes.get(), 2, "no tab changed");
        session.receive(Message::SelectTab { id: 1 });
        assert_eq!(session.memory.load().tabs, [kept(PATH, true, view(4))]);
        session.receive(close_tab(1));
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
        let effects = session.receive(set(Some(LanguageChoice::Always(Language::PtBr)), None));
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
                chosen: LanguageChoice::System,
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
    fn the_language_can_follow_the_system_again() {
        let store = Memory::default();
        let mut session = session(&store);
        let set = |language| Message::Settings {
            language: Some(language),
            theme: None,
            helix: None,
        };
        session.receive(set(LanguageChoice::Always(Language::PtBr)));
        assert_eq!(session.language(), Language::PtBr);
        assert_eq!(
            session.receive(set(LanguageChoice::System))[0],
            settings(Language::EnUs, Theme::System, Some(Language::EnUs))
        );
        assert_eq!(session.language(), Language::EnUs);
        assert_eq!(session.settings.load().language, None);
    }

    #[test]
    fn a_language_chosen_that_is_the_systems_too_stays_chosen() {
        let store = Memory::default();
        let mut session = session(&store);
        let language = Some(LanguageChoice::Always(Language::EnUs));
        let effects = session.receive(Message::Settings {
            language,
            theme: None,
            helix: None,
        });
        let Effect::Tell(Reply::Settings { chosen, .. }) = &effects[0] else {
            panic!("{effects:?}");
        };
        assert_eq!(Some(*chosen), language);
        assert_eq!(session.settings.load().language, Some(Language::EnUs));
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
        let effects = session.receive(Message::Hide { id: 1 });
        assert_eq!(locks(&effects).1, ["a*"], "hidden again");
        let effects = session.receive(Message::Reveal { id: 1 });
        assert_eq!(locks(&effects).1, ["a"]);
        session.receive(close_tab(1));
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

    const ZIP: &str = "/home/ana/a.zip";

    /// Puts an export of `files` at [`ZIP`], with a profile like no other.
    fn put_export(session: &Test<'_>, files: &[(&str, &str)], locked: &[&str]) {
        let mut parcel = Parcel::of(files);
        parcel.profile = Profile {
            language: Some(Language::PtBr),
            theme: Theme::SerenoDark,
            helix: true,
            wide: true,
            locked: locked.iter().map(|&path| path.to_owned()).collect(),
        };
        let mut kept = session.archive.kept.borrow_mut();
        kept.insert(ZIP.into(), parcel);
    }

    fn answer(choices: &[(&str, Keep)]) -> Message {
        let choices = choices.iter().map(|&(path, keep)| (path.to_owned(), keep));
        Message::ImportAnswer {
            choices: Some(choices.collect()),
        }
    }

    /// The last effects of an import that worked, after those that show the
    /// notes: the settings, the `tabs` and what is said of it.
    fn imported(count: usize, tabs: Effect) -> [Effect; 3] {
        let settings = Effect::Tell(Reply::Settings {
            language: Language::PtBr,
            chosen: LanguageChoice::Always(Language::PtBr),
            theme: Theme::SerenoDark,
            helix: true,
            strings: Some(Strings::new(Language::PtBr).texts().clone()),
        });
        let done = Effect::Tell(Reply::Imported { count, wide: true });
        [settings, tabs, done]
    }

    #[test]
    fn quitting_is_closing_the_window() {
        let store = Memory::default();
        let mut first_run = new_session(&store, None);
        assert_eq!(first_run.receive(Message::Quit), [Effect::Exit]);
        let mut session = saved(&store);
        session.receive(modified(1));
        let asked = session.receive(Message::Quit);
        assert_eq!(asked, session.close());
        assert!(matches!(asked[..], [Effect::Tell(Reply::Closing { .. })]));
    }

    #[test]
    fn exporting_asks_about_unsaved_changes() {
        let store = Memory::default();
        let mut session = saved(&store);
        let clean = tabs(1, &[(1, "Untitled.md", false, None)]);
        let picks = [clean.clone(), Effect::PickExport];
        assert_eq!(session.receive(Message::Export), picks);
        session.receive(modified(1));
        let note = Named {
            id: 1,
            name: "Untitled".to_owned(),
        };
        let asked = Effect::Tell(Reply::Closing {
            exporting: true,
            notes: vec![note],
        });
        assert_eq!(session.receive(Message::Export), [asked]);
        let save = Message::CloseAnswer {
            choice: Choice::Save,
            texts: vec![Text {
                id: 1,
                text: "b".to_owned(),
            }],
        };
        let saved = Effect::Tell(Reply::Saved { id: 1 });
        assert_eq!(session.receive(save), [saved, clean, Effect::PickExport]);
        assert_eq!(store.get(PATH).as_deref(), Some(&b"b"[..]));
    }

    #[test]
    fn an_export_has_the_settings() {
        let store = Memory::default();
        let settings = Settings {
            folder: Some("/notes".into()),
            language: Some(Language::EnUs),
            theme: Theme::SerenoLight,
            helix: true,
        };
        let state = State {
            wide: true,
            ..State::default()
        };
        store.put(PATH, b"a");
        let mut session = session_with(&store, settings, state);
        let path = "~/a.zip".to_owned();
        assert_eq!(
            session.export_to(Path::new(ZIP)),
            [Effect::Tell(Reply::Exported { path })]
        );
        let kept = session.archive.kept.borrow()[Path::new(ZIP)].clone();
        let profile = Profile {
            language: Some(Language::EnUs),
            theme: Theme::SerenoLight,
            helix: true,
            wide: true,
            locked: BTreeSet::new(),
        };
        assert_eq!(kept.profile, profile);
        assert_eq!(kept.items.len(), 1);
        store.refuse(true);
        let reason = "permission denied".to_owned();
        assert_eq!(
            session.export_to(Path::new(ZIP)),
            [Effect::Tell(Reply::NotExported { reason })]
        );
    }

    #[test]
    fn an_import_with_nothing_to_ask_comes_in_at_once() {
        let store = Memory::default();
        let mut session = session(&store);
        session.receive(Message::Ready);
        let import = Message::Import { folder: None };
        assert_eq!(session.receive(import), [Effect::PickImport]);
        put_export(&session, &[("a.md", "1")], &["a.md"]);
        let effects = session.import_from(ZIP.into());
        let Effect::Tell(Reply::Tree { entries, .. }) = &effects[0] else {
            panic!("the tree comes first");
        };
        assert!(entries[0].locked);
        let untitled = tabs(1, &[(1, "Untitled", false, None)]);
        assert_eq!(effects[1], untitled);
        let mut renamed = untitled;
        if let Effect::Tell(Reply::Tabs { tabs, .. }) = &mut renamed {
            "Sem título".clone_into(&mut tabs[0].name);
        }
        assert_eq!(effects[2..], imported(1, renamed));
        let settings = session.settings.load();
        assert_eq!(settings.folder, Some("/notes".into()));
        assert_eq!(settings.theme, Theme::SerenoDark);
        assert!(session.state.wide);
        let kept = session.memory.load().locked;
        assert_eq!(kept, BTreeSet::from(["/notes/a.md".into()]));
    }

    #[test]
    fn an_import_can_bring_the_language_of_the_system() {
        let store = Memory::default();
        let mut session = session(&store);
        session.system = Language::PtBr;
        session.receive(Message::Settings {
            language: Some(LanguageChoice::Always(Language::EnUs)),
            theme: None,
            helix: None,
        });
        let parcels = &session.archive.kept;
        parcels.borrow_mut().insert(ZIP.into(), Parcel::default());
        session.import_from(ZIP.into());
        assert_eq!(session.settings.load().language, None);
        assert_eq!(session.language(), Language::PtBr);
    }

    #[test]
    fn an_import_asks_about_what_differs() {
        let store = Memory::default();
        let mut session = session(&store);
        store.put("/notes/a.md", b"here");
        store.put("/notes/b.png", b"here");
        session.receive(open("a.md"));
        put_export(&session, &[("a.md", "there"), ("b.png", "there")], &[]);
        let conflict = |path: &str, name: &str| Conflict {
            path: path.to_owned(),
            name: name.to_owned(),
        };
        let asked = [Effect::Tell(Reply::Conflicts {
            files: vec![conflict("a.md", "a"), conflict("b.png", "b.png")],
        })];
        assert_eq!(session.import_from(ZIP.into()), asked);
        // Cancelled, nothing comes in, and a late answer finds nothing.
        let cancel = Message::ImportAnswer { choices: None };
        assert_eq!(session.receive(cancel), []);
        assert_eq!(session.receive(answer(&[])), []);
        assert_eq!(store.get("/notes/a.md").as_deref(), Some(&b"here"[..]));

        assert_eq!(session.import_from(ZIP.into()), asked);
        let choices = [("a.md", Keep::Replace), ("b.png", Keep::Current)];
        let effects = session.receive(answer(&choices));
        let shown = tabs(1, &[(1, "a.md", false, None)]);
        let load = Effect::Tell(Reply::Load {
            id: 1,
            text: "there".to_owned(),
        });
        assert!(matches!(effects[0], Effect::Tell(Reply::Tree { .. })));
        assert_eq!(effects[1..3], [shown.clone(), load]);
        assert_eq!(effects[3..], imported(1, shown));
        assert_eq!(store.trashed(), ["/notes/a.md"]);
    }

    #[test]
    fn a_replaced_note_with_unsaved_changes_keeps_them() {
        let store = Memory::default();
        let mut session = saved(&store);
        session.receive(modified(1));
        put_export(&session, &[("Untitled.md", "there")], &[]);
        session.import_from(ZIP.into());
        let effects = session.receive(answer(&[("Untitled.md", Keep::Replace)]));
        let shown = tabs(1, &[(1, "Untitled.md", true, Some("changed"))]);
        assert_eq!(effects[1..3], [shown, on_disk(1, Some("a"))]);
    }

    #[test]
    fn importing_on_the_first_run_uses_the_folder_written() {
        let store = Memory::default();
        let mut session = new_session(&store, None);
        let import = |folder: &str| Message::Import {
            folder: Some(folder.to_owned()),
        };
        // What is no export leaves everything as it was.
        assert_eq!(session.receive(import("~/N")), [Effect::PickImport]);
        let foreign = Effect::Tell(Reply::NotImported {
            why: "foreign",
            reason: None,
        });
        assert_eq!(session.import_from("/other".into()), [foreign]);
        assert!(!(&store).is_folder(Path::new("/home/ana/N")));

        put_export(&session, &[("a.md", "1")], &[]);
        session.receive(import("N"));
        let refused = Effect::Tell(Reply::NoFolder { reason: None });
        assert_eq!(session.import_from(ZIP.into()), [refused]);
        assert_eq!(store.get("/home/ana/N/a.md"), None);

        session.receive(import("~/N"));
        let effects = session.import_from(ZIP.into());
        assert!(matches!(effects[0], Effect::Tell(Reply::Tree { .. })));
        let last = effects.last();
        assert!(matches!(
            last,
            Some(Effect::Tell(Reply::Imported { count: 1, .. }))
        ));
        assert!(store.get("/home/ana/N/a.md").is_some());
        let folder = session.settings.load().folder;
        assert_eq!(folder, Some("/home/ana/N".into()));
    }

    #[test]
    fn an_import_that_stops_says_why_and_shows_what_came_in() {
        let store = Memory::default();
        let mut session = session(&store);
        store.put("/notes/b.md", b"here");
        put_export(&session, &[("a.md", "1"), ("b.md", "2")], &[]);
        session.import_from(ZIP.into());
        session.archive.cut.set(Some(1));
        let failed = Effect::Tell(Reply::NotImported {
            why: "failed",
            reason: Some("unexpected end of file".to_owned()),
        });
        let untitled = tabs(1, &[(1, "Untitled", false, None)]);
        assert_eq!(
            session.receive(answer(&[])),
            [tree(&["a.md", "b.md"]), untitled, failed]
        );
        assert_eq!(session.theme(), Theme::System);
    }

    #[test]
    fn a_newer_export_is_refused_as_such() {
        let newer = Reply::NotImported {
            why: "newer",
            reason: None,
        };
        assert_eq!(not_imported(ArchiveError::Newer), Effect::Tell(newer));
    }

    const GIF: &[u8] = b"GIF89a";

    fn errand(at: Option<usize>, address: Option<&str>) -> Errand {
        Errand {
            id: 1,
            at,
            address: address.map(str::to_owned),
        }
    }

    /// What came of bringing images in: where they go and how many, or why not.
    fn outcome(effects: Vec<Effect>) -> (Option<Errand>, usize, Option<String>) {
        match <[Effect; 1]>::try_from(effects) {
            Ok([Effect::Tell(Reply::Brought { errand, names })]) => {
                (Some(errand), names.len(), None)
            }
            Ok([Effect::Tell(Reply::NotBrought { id: 1, reason })]) => (None, 0, reason),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn images_are_read_from_the_folders_of_the_session() {
        let store = Memory::default();
        let places = Places {
            root: "/notes".into(),
            home: "/home/ana".into(),
        };
        assert_eq!(session(&store).places(), places);
    }

    #[test]
    fn images_copied_and_picked_are_asked_for() {
        let store = Memory::default();
        let mut session = session(&store);
        let here = errand(None, None);
        assert_eq!(
            session.receive(Message::PasteImages { id: 1 }),
            [Effect::ReadClipboard(here.clone())]
        );
        assert_eq!(
            session.receive(Message::PickImages { id: 1 }),
            [Effect::PickImages(here.clone())]
        );
        assert_eq!(session.bring(here.clone(), Ok(Vec::new())), []);
        let came = session.bring(here.clone(), Ok(vec![GIF.to_vec()]));
        assert_eq!(outcome(came), (Some(here.clone()), 1, None));
        let text = session.bring(here.clone(), Ok(vec![b"a".to_vec()]));
        assert_eq!(outcome(text), (None, 0, None));
        let failed = session.bring(here, Err("no".to_owned()));
        assert_eq!(outcome(failed), (None, 0, Some("no".to_owned())));
    }

    #[test]
    fn an_image_from_elsewhere_is_brought_in() {
        let store = Memory::with("/notes/b/c.gif", GIF);
        store.put("/notes/b/a.md", b"");
        store.put("/notes/d.gif", b"GIF89a d");
        let mut session = session(&store);
        let bring = |address: &str| Message::BringImage {
            id: 1,
            address: address.to_owned(),
            at: 2,
        };
        let came = session.receive(bring("d.gif"));
        let there = |address| Some(errand(Some(2), Some(address)));
        assert_eq!(outcome(came), (there("d.gif"), 1, None), "of a new note");
        session.receive(open("b/a.md"));
        let came = session.receive(bring("c.gif"));
        assert_eq!(outcome(came), (there("c.gif"), 1, None));
        assert!(outcome(session.receive(bring("d.gif"))).2.is_some());
        let web = "https://a.b/c.gif";
        assert_eq!(
            session.receive(bring(web)),
            [Effect::Download(web.to_owned(), errand(Some(2), Some(web)))]
        );
        assert_eq!(session.receive(bring("data:image/gif,a://b")), []);
        let dropped = session.receive(Message::DropImages {
            id: 1,
            files: vec!["/notes/b/c.gif".into(), "/notes/d.gif".into()],
            at: 0,
        });
        assert_eq!(outcome(dropped), (Some(errand(Some(0), None)), 2, None));
    }

    #[test]
    fn unused_images_are_told_of_and_cleaned() {
        let store = Memory::default();
        let mut session = session(&store);
        let place = "/notes/.images/20261228T143205Z-3fa94c1b.gif";
        store.put(place, GIF);
        let texts = Vec::new();
        let tell = |reply| [Effect::Tell(reply)];
        assert_eq!(
            session.receive(Message::FindUnused {
                texts: texts.clone()
            }),
            tell(Reply::Unused {
                count: 1,
                size: 6,
                recent: 0
            })
        );
        store.refuse(true);
        let refused = session.receive(Message::CleanUnused {
            texts: texts.clone(),
        });
        assert!(matches!(
            &refused[..],
            [Effect::Tell(Reply::NotCleaned {
                note: None,
                reason: Some(_),
                drive: false,
            })]
        ));
        store.put("/notes/a.md", b"");
        assert_eq!(
            session.receive(Message::FindUnused {
                texts: texts.clone()
            }),
            tell(Reply::NotCleaned {
                note: Some("a.md".to_owned()),
                reason: None,
                drive: false,
            })
        );
        store.refuse(false);
        assert_eq!(
            session.receive(Message::CleanUnused { texts }),
            tell(Reply::Cleaned { count: 1 })
        );
        assert_eq!(store.trashed(), [place]);
    }

    fn sync(state: &'static str, email: Option<&str>) -> Reply {
        Reply::Sync {
            state,
            email: email.map(str::to_owned),
            kept: true,
            problem: None,
            reason: None,
        }
    }

    /// A session that offers to sync, with this account connected before.
    fn syncing<'a>(store: &'a Memory, account: Option<&str>) -> Test<'a> {
        store.create_folder_at("/notes");
        let settings = Settings {
            folder: Some("/notes".into()),
            ..Settings::default()
        };
        let state = State {
            account: account.map(str::to_owned),
            ..State::default()
        };
        let mut session = session_with(store, settings, state);
        session.offer_sync();
        session
    }

    fn connected(email: &str, kept: bool) -> News {
        let email = email.to_owned();
        News::Connected { email, kept }
    }

    const ANA: &str = "ana@example.com";

    fn ordered(open: &[&str], soon: bool) -> Effect {
        Effect::Cloud(Order::Sync {
            scope: Scope {
                account: ANA.to_owned(),
                folder: "/notes".into(),
                open: open.iter().map(|&it| it.to_owned()).collect(),
                private: BTreeSet::new(),
                seen: 0,
            },
            soon,
        })
    }

    /// The order to sync with these notes in tabs.
    fn sync_now(open: &[&str]) -> Effect {
        ordered(open, false)
    }

    fn sync_soon(open: &[&str]) -> Effect {
        ordered(open, true)
    }

    /// A session with an account connected, open.
    fn on(store: &Memory) -> Test<'_> {
        let mut session = syncing(store, Some(ANA));
        assert!(session.receive(Message::Ready).contains(&sync_now(&[])));
        session
    }

    fn standing(state: &'static str, reason: Option<&str>) -> Vec<Effect> {
        let reason = reason.map(str::to_owned);
        vec![Effect::Tell(Reply::Standing { state, reason })]
    }

    /// The notes were synced, with these in tabs changed in Drive.
    fn synced(waiting: &[&str], failed: Option<&str>) -> News {
        News::Synced(Synced {
            waiting: waiting.iter().map(|&it| it.to_owned()).collect(),
            failed: failed.map(str::to_owned),
        })
    }

    /// The tabs with the note `a.md` alone, and its notice.
    fn alone(modified: bool, notice: Option<&'static str>) -> Effect {
        tabs(1, &[(1, "a.md", modified, notice)])
    }

    /// A session with the note `a.md` in its tab, which changed in Drive.
    fn behind(store: &Memory) -> Test<'_> {
        store.put("/notes/a.md", b"mine");
        let mut session = on(store);
        session.receive(open("a.md"));
        let effects = session.hear(synced(&["a.md"], None));
        assert_eq!(effects[1..], [alone(false, Some("elsewhere"))]);
        session
    }

    fn take(text: Option<&str>) -> Message {
        Message::Take {
            id: 1,
            text: text.map(str::to_owned),
        }
    }

    fn loaded(text: &str) -> Effect {
        let text = text.to_owned();
        Effect::Tell(Reply::Load { id: 1, text })
    }

    #[test]
    fn a_note_changed_on_another_computer_is_taken_from_drive() {
        let store = Memory::default();
        let mut session = behind(&store);
        // The sync may do to it what it does to those in no tab.
        let coming = alone(false, Some("coming"));
        assert_eq!(session.receive(take(None)), [coming.clone(), sync_now(&[])]);
        // Its file changes before the sync is done, and nothing is made of it.
        store.put("/notes/a.md", b"theirs");
        assert_eq!(session.look(&["/notes/a.md".into()]), []);
        let refused = Reply::NotSaved {
            id: 1,
            reason: None,
        };
        let effects = session.receive(save(1, "old"));
        assert!(effects.contains(&Effect::Tell(refused)), "{effects:?}");
        assert_eq!(store.get("/notes/a.md").unwrap(), b"theirs");
        // One that could not come is still on its way, and not asked for twice.
        let effects = session.hear(synced(&[], Some("why")));
        assert_eq!(effects[1..], std::slice::from_ref(&coming)[..]);
        assert_eq!(session.receive(take(None)), [coming]);
        assert_eq!(
            session.hear(synced(&[], None))[1..],
            [alone(false, None), loaded("theirs"), sync_soon(&["a.md"])]
        );
    }

    #[test]
    fn what_was_not_saved_is_before_taking_the_note_from_drive() {
        let store = Memory::default();
        let mut session = behind(&store);
        session.receive(modified(1));
        assert_eq!(
            session.receive(take(Some("typed"))),
            [
                alone(false, Some("coming")),
                Effect::Tell(Reply::Saved { id: 1 }),
                sync_now(&[])
            ]
        );
        assert_eq!(store.get("/notes/a.md").unwrap(), b"typed");
        // Closing waits for it to be done.
        assert!(session.close().contains(&Effect::Linger));
        // One that cannot be saved is not lost to what is in Drive.
        let store = Memory::default();
        let mut session = behind(&store);
        session.receive(modified(1));
        store.refuse(true);
        let effects = session.receive(take(Some("typed")));
        assert_eq!(effects[0], alone(true, Some("elsewhere")));
        assert!(matches!(
            effects[1..],
            [Effect::Tell(Reply::NotSaved { id: 1, .. })]
        ));
    }

    #[test]
    fn what_is_on_disk_is_settled_before_what_is_in_drive() {
        let store = Memory::default();
        let mut session = behind(&store);
        store.put("/notes/a.md", b"other");
        session.look(&["/notes/a.md".into()]);
        assert_eq!(session.tabs(), alone(false, Some("changed")));
        session.receive(Message::Reload { id: 1 });
        assert_eq!(session.tabs(), alone(false, Some("elsewhere")));
    }

    #[test]
    fn a_note_that_is_not_behind_is_not_taken() {
        let store = Memory::default();
        let mut session = behind(&store);
        session.hear(synced(&[], None));
        assert_eq!(session.receive(take(Some("b"))), [alone(false, None)]);
        assert_eq!(store.get("/notes/a.md").unwrap(), b"mine");
    }

    #[test]
    fn a_note_deleted_on_its_way_says_so() {
        let store = Memory::default();
        let mut session = behind(&store);
        session.receive(take(None));
        store.remove("/notes/a.md");
        let effects = session.hear(synced(&[], None));
        assert_eq!(
            effects[1..3],
            [alone(false, Some("gone")), on_disk(1, None)]
        );
        store.put("/notes/a.md", &[0xff]);
        let mut session = behind(&store);
        session.receive(take(None));
        store.put("/notes/a.md", &[0xff]);
        let effects = session.hear(synced(&[], None));
        assert_eq!(effects[1], alone(false, Some("changed")));
        assert!(effects.contains(&Effect::Tell(Reply::NotText { id: 1 })));
    }

    #[test]
    fn drive_is_looked_at_before_images_are_cleaned() {
        let looked = |clean| Effect::Tell(Reply::Looked { clean });
        let refused = |note: Option<&str>| {
            Effect::Tell(Reply::NotCleaned {
                note: note.map(str::to_owned),
                reason: None,
                drive: true,
            })
        };
        let look = |clean| Message::LookFirst { clean };
        // With no account, what is here is all there is.
        let store = Memory::default();
        assert_eq!(session(&store).receive(look(true)), [looked(true)]);
        assert_eq!(syncing(&store, None).receive(look(false)), [looked(false)]);
        let mut session = on(&store);
        let looking = [Effect::Tell(Reply::Looking), sync_now(&[])];
        for clean in [false, true] {
            assert_eq!(session.receive(look(clean)), looking);
            // Sending is on the way to it.
            session.hear(News::Notes(Standing::Sending));
            let effects = session.hear(synced(&[], None));
            assert_eq!(effects.last(), Some(&looked(clean)));
            // Told once.
            let effects = session.hear(synced(&[], None));
            assert!(!effects.contains(&looked(clean)), "{effects:?}");
        }
        session.receive(look(true));
        session.receive(Message::CancelLook);
        let effects = session.hear(synced(&[], None));
        assert!(!effects.contains(&looked(true)), "{effects:?}");
        // What an open note has in Drive is not known.
        session.receive(look(true));
        let effects = session.hear(synced(&["a.md", "b.md"], None));
        assert_eq!(effects.last(), Some(&refused(Some("a.md"))));
        assert!(!effects.contains(&looked(true)));
        // Nor is anything when it cannot be reached, or all did not come.
        let offline = Standing::Stopped(Trouble::Offline(String::new()));
        for news in [News::Notes(offline), synced(&[], Some("why"))] {
            session.receive(look(true));
            let effects = session.hear(news);
            let count = effects.iter().filter(|it| **it == refused(None)).count();
            assert_eq!(count, 1, "{effects:?}");
            assert!(!effects.contains(&looked(true)));
        }
        session.receive(look(true));
        let effects = session.hear(News::Access(false));
        assert_eq!(effects.last(), Some(&refused(None)));
        // The account is there, and the sign-in is not.
        assert_eq!(session.receive(look(true)), [refused(None)]);
    }

    #[test]
    fn images_of_the_last_week_stay_while_there_is_an_account() {
        let store = Memory::default();
        store.put("/notes/.images/20261228T143205Z-3fa94c1b.gif", GIF);
        let find = || Message::FindUnused { texts: Vec::new() };
        let clean = || Message::CleanUnused { texts: Vec::new() };
        let found = |count, size, recent| {
            let reply = Reply::Unused {
                count,
                size,
                recent,
            };
            [Effect::Tell(reply)]
        };
        let mut session = on(&store);
        assert_eq!(session.receive(find()), found(0, 0, 1));
        let effects = session.receive(clean());
        assert_eq!(effects[0], Effect::Tell(Reply::Cleaned { count: 0 }));
        session.receive(Message::Disconnect);
        assert_eq!(session.receive(find()), found(1, 6, 0));
        assert_eq!(
            session.receive(clean()),
            [Effect::Tell(Reply::Cleaned { count: 1 })]
        );
    }

    #[test]
    fn a_private_note_moved_by_a_sync_stays_private() {
        let store = Memory::default();
        store.put("/notes/a.md", b"a");
        store.put("/notes/b.md", b"b");
        let mut session = on(&store);
        let follows = || {
            News::Shifted(Shift::Follows {
                from: "/notes/a.md".into(),
                to: "/notes/b.md".into(),
            })
        };
        let gone = || News::Shifted(Shift::Gone("/notes/a.md".into()));
        assert_eq!(session.hear(follows()), []);
        assert_eq!(session.hear(gone()), []);
        session.receive(lock("a.md", true));
        session.receive(open("b.md"));
        // One that was open is hidden at once.
        let effects = session.hear(follows());
        assert_eq!(
            locks(&effects),
            (vec!["a.md", "b.md"], vec!["b*".to_owned()])
        );
        let effects = session.hear(gone());
        assert_eq!(locks(&effects), (vec!["b.md"], vec!["b*".to_owned()]));
        let kept = session.memory.load().locked;
        assert_eq!(kept, BTreeSet::from(["/notes/b.md".into()]));
    }

    #[test]
    fn which_notes_are_private_goes_to_drive_and_comes_from_it() {
        let store = Memory::default();
        store.put("/notes/a.md", b"a");
        store.put("/notes/b.md", b"b");
        let mut session = on(&store);
        let order = |session: &mut Test, message| {
            let effects = session.receive(message);
            let order = effects.into_iter().find_map(|effect| match effect {
                Effect::Cloud(Order::Sync { scope, soon }) => Some((scope, soon)),
                _ => None,
            });
            let (scope, soon) = order.unwrap();
            assert!(soon);
            (scope.private, scope.seen)
        };
        let paths = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<BTreeSet<_>>();
        let sent = order(&mut session, lock("a.md", true));
        assert_eq!(sent, (paths(&["/notes/a.md"]), 0));
        // From another computer, one that is open hides at once.
        session.receive(open("b.md"));
        let private = || News::Shifted(Shift::Private("/notes/b.md".into()));
        let effects = session.hear(private());
        let open = vec!["b*".to_owned()];
        assert_eq!(locks(&effects), (vec!["a.md", "b.md"], open));
        assert_eq!(
            session.memory.load().locked,
            paths(&["/notes/a.md", "/notes/b.md"])
        );
        // Told again, it hides nothing that the user asked to see.
        assert_eq!(session.hear(private()), []);
        let public = || News::Shifted(Shift::Public("/notes/a.md".into()));
        let effects = session.hear(public());
        assert_eq!(locks(&effects).0, ["b.md"]);
        assert_eq!(session.hear(public()), []);
        // Each order says how much of that it knows of.
        let sent = order(&mut session, lock("a.md", true));
        assert_eq!(sent, (paths(&["/notes/a.md", "/notes/b.md"]), 4));
    }

    #[test]
    fn with_no_account_no_note_waits_for_drive() {
        let store = Memory::default();
        let mut session = behind(&store);
        let effects = session.receive(Message::Disconnect);
        assert!(effects.contains(&alone(false, None)), "{effects:?}");
        // One that had come already is told as any change on disk.
        let mut session = behind(&store);
        session.receive(take(None));
        store.put("/notes/a.md", b"theirs");
        let effects = session.hear(News::Access(false));
        assert_eq!(effects[1], alone(false, None));
        assert_eq!(
            effects[2..],
            [alone(false, Some("changed")), on_disk(1, Some("mine"))]
        );
    }

    #[test]
    fn a_notebook_with_no_sync_says_nothing_of_it() {
        let store = Memory::default();
        let mut session = session(&store);
        let effects = session.receive(Message::Ready);
        let is_sync =
            |it: &Effect| matches!(it, Effect::Tell(Reply::Sync { .. }) | Effect::Cloud(_));
        assert!(!effects.iter().any(is_sync), "{effects:?}");
        assert_eq!(session.receive(Message::Connect), []);
        assert_eq!(session.receive(Message::Disconnect), []);
    }

    #[test]
    fn an_account_is_connected_and_disconnected() {
        let store = Memory::default();
        let mut session = syncing(&store, None);
        let effects = session.receive(Message::Ready);
        assert!(effects.contains(&Effect::Tell(sync("off", None))));
        assert_eq!(
            session.receive(Message::Connect),
            [
                Effect::Tell(sync("waiting", None)),
                Effect::Cloud(Order::Connect)
            ]
        );
        // Asked twice, it signs in once.
        assert_eq!(session.receive(Message::Connect), []);
        assert_eq!(
            session.hear(News::SignInAt("https://a".to_owned())),
            [Effect::Browse("https://a".to_owned())]
        );
        // Nothing goes to an account that the user did not say is the right one.
        assert_eq!(session.receive(Message::Accept), []);
        assert_eq!(
            session.hear(News::SignedIn(ANA.to_owned())),
            [Effect::Tell(sync("asking", Some(ANA)))]
        );
        assert_eq!(session.memory.load().account, None);
        // The keyring of last time has nothing to say of it.
        assert_eq!(
            session.hear(News::Access(false)),
            [Effect::Tell(sync("asking", Some(ANA)))]
        );
        assert_eq!(
            session.receive(Message::Accept),
            [Effect::Cloud(Order::Accept)]
        );
        assert_eq!(session.receive(Message::Accept), []);
        assert_eq!(
            session.hear(connected(ANA, true)),
            [Effect::Tell(sync("on", Some(ANA))), sync_now(&[])]
        );
        assert_eq!(session.memory.load().account.as_deref(), Some(ANA));
        assert_eq!(
            session.receive(Message::Disconnect),
            [
                Effect::Tell(sync("off", None)),
                tabs(1, &[(1, "Untitled", false, None)]),
                Effect::Cloud(Order::Disconnect)
            ]
        );
        assert_eq!(session.memory.load().account, None);
        // What was on its way when it was disconnected changes nothing.
        assert_eq!(
            session.hear(News::Access(true)),
            [Effect::Tell(sync("off", None))]
        );
        assert_eq!(session.receive(Message::Disconnect), []);
    }

    #[test]
    fn the_account_of_last_time_is_looked_for() {
        let store = Memory::default();
        let mut session = syncing(&store, Some(ANA));
        let effects = session.receive(Message::Ready);
        assert!(effects.contains(&Effect::Cloud(Order::Look)));
        // The keyring may take long to answer.
        assert!(effects.contains(&Effect::Tell(sync("on", Some(ANA)))));
        assert_eq!(
            session.hear(News::Access(true)),
            [Effect::Tell(sync("on", Some(ANA)))]
        );
        assert_eq!(
            session.hear(News::Access(false))[..1],
            [Effect::Tell(sync("again", Some(ANA)))]
        );
        // An answer that comes late does not stop a sign-in.
        session.receive(Message::Connect);
        assert_eq!(
            session.hear(News::Access(false)),
            [Effect::Tell(sync("waiting", Some(ANA)))]
        );
    }

    #[test]
    fn giving_up_leaves_the_sync_as_it_was() {
        let store = Memory::default();
        for (account, state) in [(None, "off"), (Some(ANA), "again")] {
            let mut session = syncing(&store, account);
            session.receive(Message::Connect);
            assert_eq!(
                session.receive(Message::CancelConnect),
                [Effect::Cloud(Order::Cancel)]
            );
            assert_eq!(
                session.hear(News::NotConnected(Why::GaveUp)),
                [Effect::Tell(sync(state, account))]
            );
            // It can be tried again.
            assert_eq!(session.receive(Message::Connect).len(), 2);
        }
    }

    #[test]
    fn giving_up_late_connects_nothing() {
        let store = Memory::default();
        let cancel = [Effect::Cloud(Order::Cancel)];
        let signed = |email: &str| News::SignedIn(email.to_owned());
        // Asked whether it is the right account, with another before.
        let mut session = syncing(&store, Some(ANA));
        session.receive(Message::Connect);
        assert_eq!(
            session.hear(signed("bia@example.com")),
            [Effect::Tell(sync("asking", Some("bia@example.com")))]
        );
        assert_eq!(session.receive(Message::CancelConnect), cancel);
        assert_eq!(session.receive(Message::CancelConnect), []);
        assert_eq!(session.receive(Message::Connect), []);
        assert_eq!(
            session.hear(News::NotConnected(Why::GaveUp)),
            [Effect::Tell(sync("again", Some(ANA)))]
        );
        // As the sign-in ends.
        session.receive(Message::Connect);
        assert_eq!(session.receive(Message::CancelConnect), cancel);
        assert_eq!(session.hear(signed(ANA)), []);
        assert_eq!(
            session.hear(News::NotConnected(Why::GaveUp)),
            [Effect::Tell(sync("again", Some(ANA)))]
        );
        // As it is connected. The one it was connected to is not asked about.
        session.receive(Message::Connect);
        assert_eq!(session.hear(signed(ANA)), [Effect::Cloud(Order::Accept)]);
        assert_eq!(session.receive(Message::CancelConnect), cancel);
        assert_eq!(
            session.hear(connected(ANA, true)),
            [
                Effect::Tell(sync("again", Some(ANA))),
                Effect::Cloud(Order::Disconnect)
            ]
        );
        // With no sign-in, there is nothing to give up.
        assert_eq!(session.receive(Message::CancelConnect), []);
    }

    #[test]
    fn it_says_what_went_wrong_with_the_account() {
        let store = Memory::default();
        let mut session = syncing(&store, None);
        let told = |problem: &'static str, reason: Option<&str>| {
            [Effect::Tell(Reply::Sync {
                state: "off",
                email: None,
                kept: true,
                problem: Some(problem),
                reason: reason.map(str::to_owned),
            })]
        };
        assert_eq!(
            session.hear(News::NotConnected(Why::NoAccess)),
            told("no_access", None)
        );
        assert_eq!(
            session.hear(News::NotConnected(Why::Failed("a".to_owned()))),
            told("failed", Some("a"))
        );
        assert_eq!(
            session.hear(News::NotForgotten("a".to_owned())),
            told("not_forgotten", Some("a"))
        );
        let effects = session.hear(connected(ANA, false));
        let Effect::Tell(Reply::Sync { state, kept, .. }) = effects[0] else {
            panic!("{effects:?}");
        };
        assert_eq!((state, kept), ("on", false));
    }

    #[test]
    fn what_changes_the_notes_syncs_them_in_a_moment() {
        let store = Memory::default();
        store.put("/notes/A/a.md", b"a");
        store.put("/else/b.md", b"b");
        let mut session = on(&store);
        let path = || "A/a.md".to_owned();
        for message in [
            Message::Create {
                parent: String::new(),
                name: "c".to_owned(),
                folder: false,
            },
            Message::Rename {
                path: "c.md".to_owned(),
                name: "d".to_owned(),
                replace: false,
            },
            Message::Move {
                path: "d.md".to_owned(),
                parent: "A".to_owned(),
                replace: false,
            },
            Message::Delete {
                path: "A/d.md".to_owned(),
            },
            Message::CleanUnused { texts: Vec::new() },
            Message::ImportAnswer { choices: None },
        ] {
            let effects = session.receive(message);
            let last = effects.last().unwrap();
            assert!(matches!(
                last,
                Effect::Cloud(Order::Sync { soon: true, .. })
            ));
        }
        // A note that opens is only told of, once.
        let effects = session.receive(Message::OpenNote { path: path() });
        let told = Order::Open(BTreeSet::from(["A/a.md".to_owned()]));
        assert_eq!(effects.last(), Some(&Effect::Cloud(told)));
        for message in [Message::Preview { path: path() }, Message::NewTab] {
            let effects = session.receive(message);
            assert!(!effects.iter().any(|it| matches!(it, Effect::Cloud(_))));
        }
        let text = "b".to_owned();
        let id = session
            .desk
            .tabs()
            .iter()
            .find(|it| it.content.path().is_some());
        let id = id.unwrap().id();
        let effects = session.receive(Message::Save { id, text });
        assert_eq!(effects.last(), Some(&sync_soon(&["A/a.md"])));
        let elsewhere = "/moved".to_owned();
        let effects = session.receive(Message::UseFolder { folder: elsewhere });
        let Some(Effect::Cloud(Order::Sync { scope, .. })) = effects.last() else {
            panic!("{effects:?}");
        };
        // A note that is not in the notes folder is none of the sync's.
        assert_eq!(
            (scope.folder.to_str(), scope.open.len()),
            (Some("/moved"), 0)
        );
    }

    #[test]
    fn an_import_syncs_what_it_brought() {
        let store = Memory::default();
        let mut session = on(&store);
        let parcel = Parcel::of(&[("a.md", "a")]);
        session
            .archive
            .kept
            .borrow_mut()
            .insert("/a.zip".into(), parcel);
        let effects = session.import_from("/a.zip".into());
        assert_eq!(effects.last(), Some(&sync_soon(&[])));
    }

    #[test]
    fn coming_back_to_the_window_looks_at_drive() {
        let store = Memory::default();
        assert_eq!(syncing(&store, None).return_to(), []);
        let mut session = on(&store);
        assert_eq!(session.return_to(), [sync_now(&[])]);
        // What waits to be sent is not hurried.
        session.receive(Message::Save {
            id: 1,
            text: "a".to_owned(),
        });
        let is_cloud = |it: &Effect| matches!(it, Effect::Cloud(_));
        assert!(!session.return_to().iter().any(is_cloud));
        assert_eq!(session.hear(synced(&[], None))[..1], standing("same", None));
        assert!(session.return_to().iter().any(is_cloud));
    }

    #[test]
    fn it_says_how_the_notes_stand() {
        let store = Memory::default();
        let mut session = on(&store);
        let failed = || Trouble::Failed("why".to_owned());
        for (it, state, reason) in [
            (Standing::Sending, "sending", None),
            (
                Standing::Stopped(Trouble::Offline("x".to_owned())),
                "offline",
                None,
            ),
            (Standing::Stopped(Trouble::Busy), "busy", None),
            (Standing::Stopped(Trouble::Full), "full", None),
            (Standing::Stopped(failed()), "stopped", Some("why")),
        ] {
            assert_eq!(session.hear(News::Notes(it)), standing(state, reason));
        }
        let failed = session.hear(synced(&[], Some("why")));
        assert_eq!(failed[..1], standing("stopped", Some("why")));
        assert_eq!(session.hear(synced(&[], None))[..1], standing("same", None));
        session.receive(Message::Disconnect);
        assert_eq!(session.hear(News::Notes(Standing::Sending)), []);
        assert_eq!(session.hear(synced(&[], None)), []);
    }

    #[test]
    fn closing_waits_for_what_is_still_to_be_sent() {
        let store = Memory::default();
        let save = |session: &mut Test| {
            session.receive(Message::Save {
                id: 1,
                text: "a".to_owned(),
            })
        };
        let waits = [Effect::Cloud(Order::Leave), Effect::Linger];
        let mut session = on(&store);
        assert_eq!(session.close(), [Effect::Exit]);
        save(&mut session);
        // Nothing closes by itself.
        assert_eq!(session.hear(News::Left), []);
        assert_eq!(session.close(), waits);
        assert_eq!(session.hear(News::Left), [Effect::Exit]);
        assert_eq!(session.leave(), [Effect::Exit]);
        // Opened again before that, it stays.
        session.stay();
        assert_eq!(session.leave(), []);
        session.hear(synced(&[], None));
        assert_eq!(session.close(), [Effect::Exit]);
        // With no account any more, there is nothing to wait for.
        save(&mut session);
        session.hear(News::Access(false));
        assert_eq!(session.close(), [Effect::Exit]);
        let mut session = on(&store);
        save(&mut session);
        session.receive(Message::Disconnect);
        assert_eq!(session.close(), [Effect::Exit]);
        // Saving as it closes counts too.
        let mut session = on(&store);
        session.receive(modified(1));
        session.close();
        let effects = session.receive(Message::CloseAnswer {
            choice: Choice::Save,
            texts: vec![Text {
                id: 1,
                text: "b".to_owned(),
            }],
        });
        assert!(effects.ends_with(&waits), "{effects:?}");
        assert!(!effects.contains(&Effect::Exit));
        let mut session = on(&store);
        session.receive(modified(1));
        session.close();
        let effects = session.receive(Message::CloseAnswer {
            choice: Choice::Discard,
            texts: Vec::new(),
        });
        assert!(effects.contains(&Effect::Exit), "{effects:?}");
    }
}
