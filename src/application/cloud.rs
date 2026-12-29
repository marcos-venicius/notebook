//! The user's Google account (FR-77): connecting it, keeping the access to it
//! and forgetting it. It runs on a thread of its own, takes [`Order`]s and
//! answers with [`News`].

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::drive::{Drive, Trouble};
use super::ports::{Answer, Door, Method, NoteStore, Request, Store, Vault, Web};
use super::syncing::{Ledger, Scope, Shift, Synced, Syncing};
use crate::domain::sign_in::{Brought, SCOPE, brought, form, page};

const TOKENS: &str = "https://oauth2.googleapis.com/token";
const ABOUT: &str = "https://www.googleapis.com/drive/v3/about?fields=user(emailAddress)";

/// How a form is sent.
const FORM: &str = "application/x-www-form-urlencoded";

/// How long the browser is waited for at a time, between looks at the orders.
const A_MOMENT: Duration = Duration::from_millis(200);

/// How many times longer than after a change it takes to try again what was
/// stopped.
const TIMES_TO_WAIT: u32 = 6;

/// Something that is not to be seen, not even in a message about a problem.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret")
    }
}

/// What Notebook is to Google (NFR-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// Its ID.
    pub id: String,
    /// Its secret.
    pub secret: Secret,
}

impl Client {
    /// The one this binary was built with; none when it was built with none,
    /// or with a part of one.
    #[must_use]
    pub fn new(id: Option<&str>, secret: Option<&str>) -> Option<Self> {
        let given = |text: Option<&str>| text.filter(|it| !it.is_empty()).map(str::to_owned);
        Some(Self {
            id: given(id)?,
            secret: Secret(given(secret)?),
        })
    }
}

/// Something to be done about the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Say whether the access to the account is still here.
    Look,
    /// Sign in, in the browser.
    Connect,
    /// Take the account that signed in, as the user said.
    Accept,
    /// Stop waiting for the browser, or let go of who signed in.
    Cancel,
    /// Forget the access to the account.
    Disconnect,
    /// Make the notes here and in Drive the same (FR-78, FR-80).
    Sync {
        /// Which notes.
        scope: Scope,
        /// Whether something here changed, and may again in a moment: it is
        /// then waited for.
        soon: bool,
    },
    /// These notes are in tabs now, by path: nothing is done to them (FR-79).
    Open(BTreeSet<String>),
    /// Send now what is still to be sent, and say when that is done.
    Leave,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Whether the access to the account is still here.
    Access(bool),
    /// The user is to sign in at this address.
    SignInAt(String),
    /// This account signed in. It waits for the user to accept it.
    SignedIn(String),
    /// The account is connected.
    Connected {
        /// Its email.
        email: String,
        /// Whether the access will still be here the next time.
        kept: bool,
    },
    /// No account was connected.
    NotConnected(Why),
    /// The access could not be taken out of the keyring, for this reason.
    NotForgotten(String),
    /// How the notes stand, until they are synced.
    Notes(Standing),
    /// A sync is moving notes here.
    Shifted(Shift),
    /// The notes here and in Drive are the same, but for what this says.
    Synced(Synced),
    /// There is no more to do before closing.
    Left,
}

/// How the notes here and in Drive are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Something here is about to be sent, or being sent.
    Sending,
    /// Something keeps them from being the same. It is tried again later.
    Stopped(Trouble),
}

/// The notes here, for [`Cloud`].
#[derive(Debug)]
pub struct Notes<S, L> {
    /// This computer.
    pub store: S,
    /// Where the ledger is.
    pub ledger: L,
    /// Gives the MD5 of what is in a file, which is what Drive says of it.
    pub sum: fn(&[u8]) -> String,
    /// What a copy is called after the note: this computer and the day.
    pub copy: fn() -> String,
}

/// What is known from one order to the next.
#[derive(Debug, Default)]
struct Work {
    /// The orders that came in the middle of a sync.
    orders: RefCell<VecDeque<Order>>,
    /// The notes to sync, and when.
    due: Option<(Scope, Instant)>,
    /// All that syncs told of where notes went and which are private, since
    /// the notes to sync may have been taken before some of it.
    told: RefCell<Vec<Shift>>,
    /// What gives the access, as the keyring has it.
    refresh: Option<Secret>,
    /// The access, which holds for an hour.
    access: Option<Secret>,
    /// Who signed in and is not accepted yet, by email, with what Google gave.
    pending: Option<(String, Tokens)>,
}

/// Why no account was connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The user gave up, or took too long.
    GaveUp,
    /// The user signed in and left out the access to Drive.
    NoAccess,
    /// Something went wrong, which this says.
    Failed(String),
}

/// What Google gives for a code.
#[derive(Debug, Deserialize)]
struct Tokens {
    access_token: Secret,
    refresh_token: Secret,
    #[serde(default)]
    scope: String,
}

/// What Google gives for what gives the access.
#[derive(Debug, Deserialize)]
struct Access {
    access_token: Secret,
}

#[derive(Debug, Deserialize)]
struct About {
    user: User,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    email_address: String,
}

/// Whether `order` stops a sync that is on its way.
const fn stops(order: &Order) -> bool {
    matches!(
        order,
        Order::Sync { .. } | Order::Disconnect | Order::Open(_)
    )
}

/// The account, and the way to it.
#[derive(Debug)]
pub struct Cloud<W, V, D, S, L> {
    /// What Notebook is to Google.
    pub client: Client,
    /// The internet.
    pub web: W,
    /// Where the access is kept.
    pub vault: V,
    /// Opens a way for the browser to come back.
    pub open_door: fn() -> Result<D, String>,
    /// Makes a text that no one can guess, and gives it with its SHA-256, as
    /// PKCE has them.
    pub prove: fn() -> Result<(String, String), String>,
    /// How long the user has to sign in.
    pub patience: Duration,
    /// What the browser shows once it came back.
    pub farewell: String,
    /// The notes.
    pub notes: Notes<S, L>,
    /// How long after something changes it is sent, so that what changes again
    /// and again is sent once.
    pub pause: Duration,
}

impl<W: Web, V: Vault, D: Door, S: NoteStore, L: Store<Ledger>> Cloud<W, V, D, S, L> {
    /// Does each of `orders`, telling what happens, until no more can come.
    pub fn run(&self, orders: &Receiver<Order>, tell: &dyn Fn(News)) {
        let mut work = Work::default();
        loop {
            let held = work.orders.get_mut().pop_front();
            let order = match (held, &work.due) {
                (Some(order), _) => order,
                (None, None) => match orders.recv() {
                    Ok(order) => order,
                    Err(_) => return,
                },
                (None, Some((_, at))) => {
                    match orders.recv_timeout(at.saturating_duration_since(Instant::now())) {
                        Ok(order) => order,
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {
                            self.sync(orders, tell, &mut work);
                            continue;
                        }
                    }
                }
            };
            self.obey(order, orders, tell, &mut work);
        }
    }

    fn obey(&self, order: Order, orders: &Receiver<Order>, tell: &dyn Fn(News), work: &mut Work) {
        match order {
            Order::Look => {
                work.refresh = self.vault.load();
                tell(News::Access(work.refresh.is_some()));
            }
            Order::Connect => tell(match self.connect(orders, tell, work) {
                Ok(news) => news,
                Err(why) => News::NotConnected(why),
            }),
            Order::Accept => tell(match work.pending.take() {
                Some((email, tokens)) => {
                    let kept = self.vault.save(&tokens.refresh_token).is_ok();
                    work.refresh = Some(tokens.refresh_token);
                    work.access = Some(tokens.access_token);
                    News::Connected { email, kept }
                }
                None => News::NotConnected(Why::GaveUp),
            }),
            Order::Cancel => {
                if work.pending.take().is_some() {
                    tell(News::NotConnected(Why::GaveUp));
                }
            }
            Order::Open(open) => {
                if let Some((scope, _)) = &mut work.due {
                    scope.open = open;
                }
            }
            Order::Disconnect => {
                *work = Work {
                    orders: work.orders.take().into(),
                    told: work.told.take().into(),
                    ..Work::default()
                };
                if let Err(reason) = self.vault.clear() {
                    tell(News::NotForgotten(reason));
                }
            }
            Order::Sync { scope, soon } => {
                let mut at = Instant::now();
                if soon {
                    at += self.pause;
                    tell(News::Notes(Standing::Sending));
                }
                work.due = Some((scope, at));
            }
            Order::Leave => {
                self.sync(orders, tell, work);
                tell(News::Left);
            }
        }
    }

    /// Syncs the notes that are due, if any. What stops it leaves them due
    /// again, for later.
    fn sync(&self, orders: &Receiver<Order>, tell: &dyn Fn(News), work: &mut Work) {
        let Some((scope, _)) = work.due.take() else {
            return;
        };
        let mut result = self.try_sync(&scope, orders, tell, work);
        if result == Err(Trouble::SignedOut) {
            // The access no longer holds: with another, it may.
            work.access = None;
            result = self.try_sync(&scope, orders, tell, work);
        }
        let next = work.orders.borrow().iter().find(|it| stops(it)).cloned();
        if let Some(next) = next {
            // What comes next says how the notes are.
            if matches!(next, Order::Open(_)) {
                work.due = Some((scope, Instant::now()));
            }
            return;
        }
        match result {
            Ok(synced) => {
                if synced.failed.is_some() {
                    work.due = Some((scope, self.later()));
                }
                tell(News::Synced(synced));
            }
            Err(Trouble::SignedOut) => {
                work.refresh = None;
                tell(News::Access(false));
            }
            Err(trouble) => {
                work.due = Some((scope, self.later()));
                tell(News::Notes(Standing::Stopped(trouble)));
            }
        }
    }

    /// When to try again what was stopped.
    fn later(&self) -> Instant {
        Instant::now() + self.pause * TIMES_TO_WAIT
    }

    fn try_sync(
        &self,
        scope: &Scope,
        orders: &Receiver<Order>,
        tell: &dyn Fn(News),
        work: &mut Work,
    ) -> Result<Synced, Trouble> {
        let access = match work.access.take() {
            Some(access) => access,
            None => self.renew(work)?,
        };
        let syncing = Syncing {
            drive: Drive {
                web: &self.web,
                access: &access,
            },
            store: &self.notes.store,
            kept: &self.notes.ledger,
            sum: self.notes.sum,
            copy: (self.notes.copy)(),
        };
        let is_over = || {
            let mut held = work.orders.borrow_mut();
            held.extend(orders.try_iter());
            held.iter().any(stops)
        };
        let mut scope = scope.clone();
        for shift in work.told.borrow().iter().skip(scope.seen) {
            shift.apply(&mut scope.private);
        }
        let result = syncing.run(&scope, &is_over, &|shift| {
            work.told.borrow_mut().push(shift.clone());
            tell(News::Shifted(shift));
        });
        work.access = Some(access);
        result
    }

    /// Another access, for the one that ended.
    fn renew(&self, work: &mut Work) -> Result<Secret, Trouble> {
        if work.refresh.is_none() {
            work.refresh = self.vault.load();
        }
        let refresh = work.refresh.as_ref().ok_or(Trouble::SignedOut)?;
        let sent = form(&[
            ("client_id", &self.client.id),
            ("client_secret", &self.client.secret.0),
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh.0),
        ]);
        let request = Request {
            method: Method::Post,
            address: TOKENS,
            access: None,
            body: Some((FORM, sent.as_bytes())),
        };
        let Answer { status, body } = self.web.send(&request).map_err(Trouble::Offline)?;
        match status {
            200 => serde_json::from_slice(&body)
                .map(|access: Access| access.access_token)
                // What serde says might quote the body, which has secrets.
                .map_err(|_| Trouble::Failed("JSON".to_owned())),
            400 | 401 => Err(Trouble::SignedOut),
            _ => Err(Trouble::Busy),
        }
    }

    fn connect(
        &self,
        orders: &Receiver<Order>,
        tell: &dyn Fn(News),
        work: &mut Work,
    ) -> Result<News, Why> {
        let door = (self.open_door)().map_err(Why::Failed)?;
        let (verifier, challenge) = (self.prove)().map_err(Why::Failed)?;
        let (state, _) = (self.prove)().map_err(Why::Failed)?;
        let back = door.address();
        let address = page(&self.client.id, &back, &challenge, &state);
        tell(News::SignInAt(address));
        let code = self.wait(&door, &state, orders)?;
        let sent = form(&[
            ("client_id", &self.client.id),
            ("client_secret", &self.client.secret.0),
            ("code", &code),
            ("code_verifier", &verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &back),
        ]);
        let tokens: Tokens = self.ask(&Request {
            method: Method::Post,
            address: TOKENS,
            access: None,
            body: Some((FORM, sent.as_bytes())),
        })?;
        if !tokens.scope.split(' ').any(|scope| scope == SCOPE) {
            return Err(Why::NoAccess);
        }
        let about: About = self.ask(&Request {
            method: Method::Get,
            address: ABOUT,
            access: Some(&tokens.access_token),
            body: None,
        })?;
        let email = about.user.email_address;
        work.pending = Some((email.clone(), tokens));
        Ok(News::SignedIn(email))
    }

    /// The code that the browser brings.
    fn wait(&self, door: &D, state: &str, orders: &Receiver<Order>) -> Result<String, Why> {
        let start = Instant::now();
        let mut answer = Brought::Other;
        while !self.patience.saturating_sub(start.elapsed()).is_zero() {
            door.hear(A_MOMENT, &mut |target| {
                answer = brought(target, state);
                (answer != Brought::Other).then(|| self.farewell.clone())
            });
            match answer {
                Brought::Code(code) => return Ok(code),
                Brought::Refused => return Err(Why::GaveUp),
                Brought::Other => {}
            }
            match orders.try_recv() {
                Err(TryRecvError::Empty)
                | Ok(
                    Order::Look
                    | Order::Connect
                    | Order::Accept
                    | Order::Open(_)
                    | Order::Sync { .. },
                ) => {}
                Err(TryRecvError::Disconnected)
                | Ok(Order::Cancel | Order::Disconnect | Order::Leave) => {
                    return Err(Why::GaveUp);
                }
            }
        }
        Err(Why::GaveUp)
    }

    fn ask<T: for<'a> Deserialize<'a>>(&self, request: &Request) -> Result<T, Why> {
        let Answer { status, body } = self.web.send(request).map_err(Why::Failed)?;
        if status != 200 {
            return Err(Why::Failed(format!("HTTP {status}")));
        }
        // What serde says might quote the body, which has secrets.
        serde_json::from_slice(&body).map_err(|_| Why::Failed("JSON".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::PathBuf;
    use std::sync::mpsc::channel;

    use super::*;
    use crate::application::test_drive::{FakeDrive, Stored, error, sum};
    use crate::application::test_support::{Kept, Memory};

    const GIVEN: &str = r#"{"access_token":"now","refresh_token":"always",
        "scope":"openid https://www.googleapis.com/auth/drive.file"}"#;
    const WHO: &str = r#"{"user":{"emailAddress":"ana@example.com"}}"#;

    /// The address, the access and the form of a request.
    type Asked = (String, Option<String>, Option<String>);

    type Test<W> = Cloud<W, Safe, Browser, &'static Memory, &'static Kept<Ledger>>;

    /// A computer with one note, `/n/a.md`.
    fn notes() -> Notes<&'static Memory, &'static Kept<Ledger>> {
        Notes {
            store: Box::leak(Box::new(Memory::with("/n/a.md", b"1"))),
            ledger: Box::leak(Box::default()),
            sum,
            copy: || "pc".to_owned(),
        }
    }

    /// Google, which gives these answers in turn.
    #[derive(Default)]
    struct Google {
        answers: RefCell<Vec<Result<Answer, String>>>,
        asked: RefCell<Vec<Asked>>,
    }

    impl Web for Google {
        fn send(&self, request: &Request) -> Result<Answer, String> {
            self.asked.borrow_mut().push((
                request.address.to_owned(),
                request.access.map(|access| access.0.clone()),
                request.body.map(|(kind, body)| {
                    assert_eq!((kind, request.method), (FORM, Method::Post));
                    String::from_utf8(body.to_vec()).unwrap()
                }),
            ));
            self.answers.borrow_mut().remove(0)
        }
    }

    #[derive(Default)]
    struct Safe {
        kept: RefCell<Option<Secret>>,
        broken: Cell<bool>,
    }

    impl Vault for Safe {
        fn load(&self) -> Option<Secret> {
            self.kept.borrow().clone()
        }

        fn save(&self, secret: &Secret) -> Result<(), String> {
            if self.broken.get() {
                return Err("locked".to_owned());
            }
            *self.kept.borrow_mut() = Some(secret.clone());
            Ok(())
        }

        fn clear(&self) -> Result<(), String> {
            if self.broken.get() {
                return Err("locked".to_owned());
            }
            *self.kept.borrow_mut() = None;
            Ok(())
        }
    }

    /// A browser that asks first for something else, then for this.
    struct Browser(&'static str, Cell<bool>);

    impl Door for Browser {
        fn address(&self) -> String {
            "http://127.0.0.1:80".to_owned()
        }

        fn hear(&self, time: Duration, answer: &mut dyn FnMut(&str) -> Option<String>) {
            assert_eq!(time, A_MOMENT);
            if self.1.replace(true) {
                let shown = answer(self.0);
                assert_eq!(shown.is_some(), self.0.contains("state=text"));
                assert!(shown.is_none_or(|text| text == "Bye"));
            } else {
                assert_eq!(answer("/favicon.ico"), None);
            }
        }
    }

    const AGREES: fn() -> Result<Browser, String> =
        || Ok(Browser("/?state=text&code=4%2F0", Cell::default()));
    const DECLINES: fn() -> Result<Browser, String> =
        || Ok(Browser("/?state=text&error=access_denied", Cell::default()));
    const NEVER: fn() -> Result<Browser, String> = || Ok(Browser("/", Cell::default()));

    fn cloud(open_door: fn() -> Result<Browser, String>, answers: &[(u16, &str)]) -> Test<Google> {
        let answers = answers.iter().map(|&(status, body)| {
            let body = body.as_bytes().to_vec();
            Ok(Answer { status, body })
        });
        Cloud {
            client: Client::new(Some("id"), Some("hush")).unwrap(),
            web: Google {
                answers: RefCell::new(answers.collect()),
                ..Google::default()
            },
            vault: Safe::default(),
            open_door,
            prove: || Ok(("text".to_owned(), "hash".to_owned())),
            patience: Duration::from_secs(5),
            farewell: "Bye".to_owned(),
            notes: notes(),
            pause: Duration::ZERO,
        }
    }

    /// What Google answers when all goes well.
    fn both() -> [Result<Answer, String>; 2] {
        [GIVEN, WHO].map(|body| {
            let body = body.as_bytes().to_vec();
            Ok(Answer { status: 200, body })
        })
    }

    /// What happens after `orders`.
    fn after(cloud: &Test<Google>, orders: &[Order]) -> Vec<News> {
        let (order, ordered) = channel();
        let news = RefCell::new(Vec::new());
        let (first, rest) = orders.split_first().unwrap();
        order.send(first.clone()).unwrap();
        let rest = RefCell::new(rest.to_vec());
        let order = Cell::new(Some(order));
        cloud.run(&ordered, &|it| {
            // The others are given once the user is asked to sign in.
            if let Some(order) = order.take() {
                for next in rest.take() {
                    order.send(next).unwrap();
                }
                if matches!(it, News::SignInAt(_)) && cloud.patience > Duration::ZERO {
                    KEPT.with(|kept| kept.borrow_mut().push(order));
                }
            }
            news.borrow_mut().push(it.clone());
            if !matches!(it, News::SignInAt(_)) {
                KEPT.with(|kept| kept.borrow_mut().clear());
            }
        });
        news.into_inner()
    }

    /// What happens after the user signs in and gives these `orders`.
    fn signed_in(cloud: &Test<Google>, orders: &[Order]) -> Vec<News> {
        let (order, ordered) = channel();
        order.send(Order::Connect).unwrap();
        let order = Cell::new(Some(order));
        let news = RefCell::new(Vec::new());
        cloud.run(&ordered, &|it| {
            if matches!(it, News::SignedIn(_)) {
                let order = order.take().unwrap();
                for next in orders {
                    order.send(next.clone()).unwrap();
                }
            }
            news.borrow_mut().push(it);
        });
        news.into_inner()
    }

    thread_local! {
        /// Keeps the way of the orders open while the browser is waited for.
        static KEPT: RefCell<Vec<std::sync::mpsc::Sender<Order>>> = const { RefCell::new(Vec::new()) };
    }

    fn sign_in() -> News {
        News::SignInAt(page("id", "http://127.0.0.1:80", "hash", "text"))
    }

    fn not(why: Why) -> Vec<News> {
        vec![sign_in(), News::NotConnected(why)]
    }

    #[test]
    fn signing_in_connects_the_account_and_keeps_the_access() {
        let cloud = cloud(AGREES, &[(200, GIVEN), (200, WHO)]);
        let news = after(&cloud, &[Order::Connect]);
        let email = "ana@example.com".to_owned();
        // Nothing is kept until the user says that it is the right one.
        assert_eq!(news, [sign_in(), News::SignedIn(email.clone())]);
        assert_eq!(cloud.vault.load(), None);
        cloud.web.asked.borrow_mut().clear();
        cloud.web.answers.borrow_mut().extend(both());
        let news = signed_in(&cloud, &[Order::Accept, Order::Accept]);
        assert_eq!(
            news,
            [
                sign_in(),
                News::SignedIn(email.clone()),
                News::Connected { email, kept: true },
                News::NotConnected(Why::GaveUp)
            ]
        );
        assert_eq!(cloud.vault.load(), Some(Secret("always".to_owned())));
        let sent = "client_id=id&client_secret=hush&code=4%2F0&code_verifier=text\
                    &grant_type=authorization_code&redirect_uri=http%3A%2F%2F127.0.0.1%3A80";
        assert_eq!(
            *cloud.web.asked.borrow(),
            [
                (TOKENS.to_owned(), None, Some(sent.to_owned())),
                (ABOUT.to_owned(), Some("now".to_owned()), None)
            ]
        );
    }

    #[test]
    fn with_no_keyring_the_account_is_connected_all_the_same() {
        let cloud = cloud(AGREES, &[(200, GIVEN), (200, WHO)]);
        cloud.vault.broken.set(true);
        let email = "ana@example.com".to_owned();
        assert_eq!(
            signed_in(&cloud, &[Order::Accept])[2],
            News::Connected { email, kept: false }
        );
    }

    #[test]
    fn without_the_access_to_drive_nothing_is_connected() {
        let partial = r#"{"access_token":"a","refresh_token":"b","scope":"openid"}"#;
        let silent = r#"{"access_token":"a","refresh_token":"b"}"#;
        for given in [partial, silent] {
            let cloud = cloud(AGREES, &[(200, given)]);
            assert_eq!(after(&cloud, &[Order::Connect]), not(Why::NoAccess));
            assert_eq!(cloud.vault.load(), None);
        }
    }

    #[test]
    fn it_says_what_went_wrong() {
        let failed = |text: &str| not(Why::Failed(text.to_owned()));
        let refused = cloud(AGREES, &[(400, GIVEN)]);
        assert_eq!(after(&refused, &[Order::Connect]), failed("HTTP 400"));
        let odd = cloud(AGREES, &[(200, "{}")]);
        assert_eq!(after(&odd, &[Order::Connect]), failed("JSON"));
        let offline = cloud(AGREES, &[]);
        let gone = Err("no network".to_owned());
        offline.web.answers.borrow_mut().push(gone);
        assert_eq!(after(&offline, &[Order::Connect]), failed("no network"));
        let mut shut = cloud(|| Err("no port".to_owned()), &[]);
        let why = |text: &str| [News::NotConnected(Why::Failed(text.to_owned()))];
        assert_eq!(after(&shut, &[Order::Connect]), why("no port"));
        shut.open_door = AGREES;
        shut.prove = || Err("nothing random".to_owned());
        assert_eq!(after(&shut, &[Order::Connect]), why("nothing random"));
    }

    #[test]
    fn the_user_can_give_up() {
        let orders = [Order::Connect];
        assert_eq!(after(&cloud(DECLINES, &[]), &orders), not(Why::GaveUp));
        // In Notebook, disconnecting included.
        for order in [Order::Cancel, Order::Disconnect] {
            let orders = [Order::Connect, order];
            assert_eq!(after(&cloud(NEVER, &[]), &orders), not(Why::GaveUp));
        }
        // By closing it, or by letting the time pass.
        let mut slow = cloud(NEVER, &[]);
        slow.patience = Duration::ZERO;
        assert_eq!(after(&slow, &orders), not(Why::GaveUp));
        slow.patience = Duration::from_millis(1);
        assert_eq!(after(&slow, &orders), not(Why::GaveUp));
    }

    #[test]
    fn other_orders_do_not_stop_the_sign_in() {
        let cloud = cloud(AGREES, &[(200, GIVEN), (200, WHO)]);
        let news = after(&cloud, &[Order::Connect, Order::Look, Order::Connect]);
        assert!(matches!(news[1], News::SignedIn(_)), "{news:?}");
    }

    #[test]
    fn giving_up_late_connects_nothing() {
        for order in [Order::Cancel, Order::Disconnect] {
            let cloud = cloud(AGREES, &[(200, GIVEN), (200, WHO)]);
            let news = signed_in(&cloud, &[order.clone(), Order::Accept]);
            let gave_up = News::NotConnected(Why::GaveUp);
            let times = if order == Order::Cancel { 2 } else { 1 };
            assert_eq!(news[2..], vec![gave_up; times], "{order:?}");
            assert_eq!(cloud.vault.load(), None);
        }
    }

    #[test]
    fn it_says_whether_the_access_is_here_and_forgets_it() {
        let cloud = cloud(NEVER, &[]);
        assert_eq!(after(&cloud, &[Order::Look]), [News::Access(false)]);
        cloud.vault.save(&Secret("a".to_owned())).unwrap();
        let orders = [Order::Look, Order::Cancel, Order::Disconnect, Order::Look];
        assert_eq!(
            after(&cloud, &orders),
            [News::Access(true), News::Access(false)]
        );
        cloud.vault.broken.set(true);
        let reason = "locked".to_owned();
        assert_eq!(
            after(&cloud, &[Order::Disconnect]),
            [News::NotForgotten(reason)]
        );
    }

    #[test]
    fn a_binary_with_no_client_has_no_sync() {
        for (id, secret) in [(None, Some("a")), (Some("a"), None), (Some(""), Some("a"))] {
            assert_eq!(Client::new(id, secret), None);
        }
        assert_eq!(Client::new(Some("a"), Some("")), None);
    }

    #[test]
    fn secrets_are_not_shown() {
        let client = Client::new(Some("id"), Some("hush")).unwrap();
        let shown = format!("{client:?}");
        assert_eq!(shown, r#"Client { id: "id", secret: Secret }"#);
        let body = b"hush".to_vec();
        assert_eq!(format!("{:?}", Answer { status: 200, body }), "Answer(200)");
        let request = Request {
            method: Method::Post,
            address: TOKENS,
            access: None,
            body: Some((FORM, b"hush")),
        };
        assert_eq!(format!("{request:?}"), format!("Request(Post {TOKENS})"));
    }

    /// Google with a Drive, which gives an access for each `always`.
    #[derive(Default)]
    struct Whole {
        drive: FakeDrive,
        /// How each request for an access is answered; well when it is empty.
        renewals: RefCell<Vec<Result<Answer, String>>>,
        forms: RefCell<Vec<String>>,
    }

    impl Web for Whole {
        fn send(&self, request: &Request) -> Result<Answer, String> {
            if request.address != TOKENS {
                return self.drive.send(request);
            }
            assert_eq!((request.method, request.access), (Method::Post, None));
            let (kind, form) = request.body.unwrap();
            assert_eq!(kind, FORM);
            let form = String::from_utf8(form.to_vec()).unwrap();
            self.forms.borrow_mut().push(form);
            let mut renewals = self.renewals.borrow_mut();
            if renewals.is_empty() {
                let body = br#"{"access_token":"key"}"#.to_vec();
                return Ok(Answer { status: 200, body });
            }
            renewals.remove(0)
        }
    }

    fn whole() -> Test<Whole> {
        let cloud = Cloud {
            client: Client::new(Some("id"), Some("hush")).unwrap(),
            web: Whole::default(),
            vault: Safe::default(),
            open_door: NEVER,
            prove: || Ok(("text".to_owned(), "hash".to_owned())),
            patience: Duration::ZERO,
            farewell: String::new(),
            notes: notes(),
            pause: Duration::ZERO,
        };
        cloud.vault.save(&Secret("always".to_owned())).unwrap();
        cloud
    }

    fn order(soon: bool) -> Order {
        Order::Sync {
            scope: Scope {
                account: "ana".to_owned(),
                folder: "/n".into(),
                open: BTreeSet::new(),
                private: BTreeSet::new(),
                seen: 0,
            },
            soon,
        }
    }

    /// What is told of `orders`, given at once, until `count` things are.
    fn told(cloud: &Test<Whole>, orders: &[Order], count: usize) -> Vec<News> {
        let (order, ordered) = channel();
        for it in orders {
            order.send(it.clone()).unwrap();
        }
        let order = Cell::new(Some(order));
        let news = RefCell::new(Vec::new());
        cloud.run(&ordered, &|it| {
            news.borrow_mut().push(it);
            if news.borrow().len() == count {
                order.take();
            }
        });
        news.into_inner()
    }

    const SAME: News = News::Synced(Synced {
        waiting: Vec::new(),
        failed: None,
    });
    const SENDING: News = News::Notes(Standing::Sending);

    fn stopped(trouble: Trouble) -> News {
        News::Notes(Standing::Stopped(trouble))
    }

    #[test]
    fn notes_are_sent_with_an_access_that_lasts() {
        let cloud = whole();
        assert_eq!(told(&cloud, &[order(true)], 2), [SENDING, SAME]);
        assert_eq!(cloud.web.drive.tree(), ["a.md=1"]);
        let form = "client_id=id&client_secret=hush&grant_type=refresh_token&refresh_token=always";
        assert_eq!(*cloud.web.forms.borrow(), [form]);
        // Another is not asked for until it ends.
        let cloud = whole();
        let mut work = Work::default();
        let (_order, orders) = channel();
        for _ in 0..2 {
            cloud.obey(order(false), &orders, &|_| {}, &mut work);
            cloud.sync(&orders, &|it| assert_eq!(it, SAME), &mut work);
        }
        assert_eq!(cloud.web.forms.borrow().len(), 1);
    }

    #[test]
    fn what_changes_again_and_again_is_sent_once() {
        let mut cloud = whole();
        cloud.pause = Duration::from_millis(200);
        let start = Instant::now();
        let orders = [order(true), order(true), order(true)];
        let news = told(&cloud, &orders, 4);
        assert_eq!(news, [SENDING, SENDING, SENDING, SAME]);
        assert!(start.elapsed() >= cloud.pause);
        // To look at Drive, there is no wait.
        cloud.pause = Duration::from_secs(100);
        assert_eq!(told(&cloud, &[order(false)], 1), [SAME]);
        // Nor to close.
        cloud.notes.store.put("/n/b.md", b"2");
        let news = told(&cloud, &[order(true), Order::Leave], 3);
        assert_eq!(news, [SENDING, SAME, News::Left]);
        assert_eq!(cloud.web.drive.tree(), ["a.md=1", "b.md=2"]);
        assert_eq!(told(&cloud, &[Order::Leave], 1), [News::Left]);
    }

    #[test]
    fn an_access_that_ended_is_changed_for_another() {
        let cloud = whole();
        *cloud.web.drive.refuses.borrow_mut() = Some((0, Ok(error(401, "authError"))));
        *cloud.web.drive.once.borrow_mut() = true;
        assert_eq!(told(&cloud, &[order(false)], 1), [SAME]);
        assert_eq!(cloud.web.forms.borrow().len(), 2);
    }

    #[test]
    fn with_no_sign_in_that_holds_it_says_so() {
        for status in [400, 401] {
            let cloud = whole();
            let refused = || Ok(error(status, "invalid_grant"));
            *cloud.web.renewals.borrow_mut() = vec![refused(), refused()];
            assert_eq!(told(&cloud, &[order(false)], 1), [News::Access(false)]);
        }
        let cloud = whole();
        cloud.vault.clear().unwrap();
        assert_eq!(told(&cloud, &[order(false)], 1), [News::Access(false)]);
        assert_eq!(cloud.web.forms.borrow().len(), 0);
    }

    #[test]
    fn what_was_stopped_is_tried_again() {
        let odd = Answer {
            status: 200,
            body: b"{}".to_vec(),
        };
        for (answer, trouble) in [
            (Err("gone".to_owned()), Trouble::Offline("gone".to_owned())),
            (Ok(error(500, "")), Trouble::Busy),
            (Ok(odd), Trouble::Failed("JSON".to_owned())),
        ] {
            let mut cloud = whole();
            cloud.pause = Duration::from_millis(20);
            *cloud.web.renewals.borrow_mut() = vec![answer];
            let start = Instant::now();
            assert_eq!(told(&cloud, &[order(false)], 2), [stopped(trouble), SAME]);
            assert!(start.elapsed() >= Duration::from_millis(120));
            assert_eq!(cloud.web.drive.tree(), ["a.md=1"]);
        }
    }

    #[test]
    fn it_tells_where_the_notes_go_as_they_do() {
        let cloud = whole();
        told(&cloud, &[order(false)], 1);
        let rename = |file: &mut Stored| "b.md".clone_into(&mut file.name);
        cloud.web.drive.change("a.md", rename);
        let (from, to) = (PathBuf::from("/n/a.md"), "/n/b.md".into());
        let follows = Shift::Follows {
            from: from.clone(),
            to,
        };
        let expected = [
            News::Shifted(follows.clone()),
            News::Shifted(follows),
            News::Shifted(Shift::Gone(from)),
            SAME,
        ];
        assert_eq!(told(&cloud, &[order(false)], 4), expected);
    }

    #[test]
    fn an_order_given_before_a_note_became_private_does_not_undo_it() {
        let cloud = whole();
        let mut work = Work::default();
        let (_order, orders) = channel();
        let sync = |work: &mut Work, seen: usize| {
            let Order::Sync { mut scope, soon } = order(false) else {
                unreachable!();
            };
            scope.seen = seen;
            cloud.obey(Order::Sync { scope, soon }, &orders, &|_| {}, work);
            cloud.sync(&orders, &|_| {}, work);
        };
        sync(&mut work, 0);
        cloud.web.drive.change("a.md", |file| file.private = true);
        sync(&mut work, 0);
        // Neither of these knows yet, not even with the account left between.
        sync(&mut work, 0);
        assert_eq!(cloud.web.drive.private(), ["a.md"]);
        cloud.obey(Order::Disconnect, &orders, &|_| {}, &mut work);
        cloud.vault.save(&Secret("always".to_owned())).unwrap();
        sync(&mut work, 0);
        assert_eq!(cloud.web.drive.private(), ["a.md"]);
        // This one does, and the user made it public since.
        sync(&mut work, 1);
        assert_eq!(cloud.web.drive.private(), [""; 0]);
    }

    #[test]
    fn a_file_that_cannot_go_is_tried_again() {
        let mut cloud = whole();
        cloud.pause = Duration::from_millis(20);
        let refuse = |drive: &FakeDrive| {
            *drive.refuses.borrow_mut() = Some((0, Ok(error(400, "badName"))));
        };
        *cloud.web.drive.once.borrow_mut() = true;
        *cloud.web.drive.meanwhile.borrow_mut() = Some(("uploadType".to_owned(), Box::new(refuse)));
        let failed = News::Synced(Synced {
            failed: Some("HTTP 400 badName".to_owned()),
            ..Synced::default()
        });
        let start = Instant::now();
        assert_eq!(told(&cloud, &[order(false)], 2), [failed, SAME]);
        assert!(start.elapsed() >= Duration::from_millis(120));
        assert_eq!(cloud.web.drive.tree(), ["a.md=1"]);
    }

    #[test]
    fn only_what_matters_to_it_stops_a_sync() {
        let cloud = whole();
        let (sender, orders) = channel();
        let mut work = Work::default();
        cloud.obey(order(false), &orders, &|_| {}, &mut work);
        for order in [Order::Look, Order::Connect, Order::Cancel, Order::Leave] {
            sender.send(order).unwrap();
        }
        let told = Cell::new(0);
        let tell = |it| {
            assert_eq!(it, SAME);
            told.set(told.get() + 1);
        };
        cloud.sync(&orders, &tell, &mut work);
        assert_eq!(told.get(), 1);
        assert_eq!(cloud.web.drive.tree(), ["a.md=1"]);
    }

    #[test]
    fn disconnecting_stops_what_is_being_sent() {
        let cloud = whole();
        let (sender, orders) = channel();
        let mut work = Work::default();
        cloud.obey(order(false), &orders, &|_| {}, &mut work);
        sender.send(Order::Look).unwrap();
        sender.send(Order::Disconnect).unwrap();
        cloud.sync(&orders, &|it| panic!("{it:?}"), &mut work);
        assert_eq!(cloud.web.drive.tree(), [""; 0]);
        // What came meanwhile is not lost.
        assert_eq!(*work.orders.borrow(), [Order::Look, Order::Disconnect]);
        drop(sender);
        cloud.obey(order(true), &orders, &|_| {}, &mut work);
        cloud.obey(Order::Disconnect, &orders, &|_| {}, &mut work);
        assert_eq!(cloud.vault.load(), None);
        assert!(work.due.is_none() && work.refresh.is_none() && work.access.is_none());
        assert_eq!(work.orders.borrow().len(), 2);
    }

    #[test]
    fn a_note_opened_meanwhile_is_left_as_it_is() {
        let cloud = whole();
        let (sender, orders) = channel();
        let mut work = Work::default();
        cloud.obey(order(false), &orders, &|_| {}, &mut work);
        let open = BTreeSet::from(["a.md".to_owned()]);
        sender.send(Order::Open(open.clone())).unwrap();
        // It stops, says nothing yet, and is due again with that note.
        cloud.sync(&orders, &|it| panic!("{it:?}"), &mut work);
        assert_eq!(cloud.web.drive.tree(), [""; 0]);
        assert!(work.due.as_ref().unwrap().1 <= Instant::now());
        let next = work.orders.get_mut().pop_front().unwrap();
        cloud.obey(next, &orders, &|_| {}, &mut work);
        assert_eq!(work.due.as_ref().unwrap().0.open, open);
        let news = RefCell::new(Vec::new());
        cloud.sync(&orders, &|it| news.borrow_mut().push(it), &mut work);
        assert_eq!(news.into_inner(), [SAME]);
        // With nothing due, there is nothing to change.
        cloud.obey(Order::Open(open), &orders, &|_| {}, &mut work);
        assert!(work.due.is_none());
        // One to disconnect as well stops it for good.
        cloud.notes.store.put("/n/b.md", b"2");
        cloud.obey(order(false), &orders, &|_| {}, &mut work);
        sender.send(Order::Disconnect).unwrap();
        sender.send(Order::Open(BTreeSet::new())).unwrap();
        cloud.sync(&orders, &|it| panic!("{it:?}"), &mut work);
        assert!(work.due.is_none());
    }

    #[test]
    fn with_no_keyring_the_notes_are_synced_until_it_closes() {
        let cloud = cloud(AGREES, &[(200, GIVEN), (200, WHO), (503, "")]);
        cloud.vault.broken.set(true);
        let mut work = Work::default();
        let (_order, orders) = channel();
        cloud.obey(Order::Connect, &orders, &|_| {}, &mut work);
        cloud.obey(Order::Accept, &orders, &|_| {}, &mut work);
        assert_eq!(work.access.take(), Some(Secret("now".to_owned())));
        assert_eq!(cloud.renew(&mut work), Err(Trouble::Busy));
        let asked = cloud.web.asked.borrow();
        let form = asked[2].2.as_ref().unwrap();
        assert!(form.ends_with("refresh_token=always"));
    }
}
