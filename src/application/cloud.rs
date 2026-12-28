//! The user's Google account (FR-77): connecting it, keeping the access to it
//! and forgetting it. It runs on a thread of its own, takes [`Order`]s and
//! answers with [`News`].

use std::fmt;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::ports::{Answer, Door, Request, Vault, Web};
use crate::domain::sign_in::{Brought, SCOPE, brought, form, page};

const TOKENS: &str = "https://oauth2.googleapis.com/token";
const ABOUT: &str = "https://www.googleapis.com/drive/v3/about?fields=user(emailAddress)";

/// How long the browser is waited for at a time, between looks at the orders.
const A_MOMENT: Duration = Duration::from_millis(200);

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Say whether the access to the account is still here.
    Look,
    /// Sign in, in the browser.
    Connect,
    /// Stop waiting for the browser.
    Cancel,
    /// Forget the access to the account.
    Disconnect,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Whether the access to the account is still here.
    Access(bool),
    /// The user is to sign in at this address.
    SignInAt(String),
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

#[derive(Debug, Deserialize)]
struct About {
    user: User,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    email_address: String,
}

/// The account, and the way to it.
#[derive(Debug)]
pub struct Cloud<W, V, D> {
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
}

impl<W: Web, V: Vault, D: Door> Cloud<W, V, D> {
    /// Does each of `orders`, telling what happens, until no more can come.
    pub fn run(&self, orders: &Receiver<Order>, tell: &dyn Fn(News)) {
        while let Ok(order) = orders.recv() {
            match order {
                Order::Look => tell(News::Access(self.vault.load().is_some())),
                Order::Connect => tell(match self.connect(orders, tell) {
                    Ok(news) => news,
                    Err(why) => News::NotConnected(why),
                }),
                // There was nothing to wait for any more.
                Order::Cancel => {}
                Order::Disconnect => {
                    if let Err(reason) = self.vault.clear() {
                        tell(News::NotForgotten(reason));
                    }
                }
            }
        }
    }

    fn connect(&self, orders: &Receiver<Order>, tell: &dyn Fn(News)) -> Result<News, Why> {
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
            address: TOKENS,
            access: None,
            form: Some(&sent),
        })?;
        if !tokens.scope.split(' ').any(|scope| scope == SCOPE) {
            return Err(Why::NoAccess);
        }
        let about: About = self.ask(&Request {
            address: ABOUT,
            access: Some(&tokens.access_token),
            form: None,
        })?;
        Ok(News::Connected {
            email: about.user.email_address,
            kept: self.vault.save(&tokens.refresh_token).is_ok(),
        })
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
                Err(TryRecvError::Empty) | Ok(Order::Look | Order::Connect) => {}
                Err(TryRecvError::Disconnected) | Ok(Order::Cancel | Order::Disconnect) => {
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
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc::channel;

    use super::*;

    const GIVEN: &str = r#"{"access_token":"now","refresh_token":"always",
        "scope":"openid https://www.googleapis.com/auth/drive.file"}"#;
    const WHO: &str = r#"{"user":{"emailAddress":"ana@example.com"}}"#;

    /// The address, the access and the form of a request.
    type Asked = (String, Option<String>, Option<String>);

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
                request.form.map(str::to_owned),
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

    fn cloud(
        open_door: fn() -> Result<Browser, String>,
        answers: &[(u16, &str)],
    ) -> Cloud<Google, Safe, Browser> {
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
        }
    }

    /// What happens after `orders`.
    fn after(cloud: &Cloud<Google, Safe, Browser>, orders: &[Order]) -> Vec<News> {
        let (order, ordered) = channel();
        let news = RefCell::new(Vec::new());
        let (first, rest) = orders.split_first().unwrap();
        order.send(*first).unwrap();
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
        assert_eq!(news, [sign_in(), News::Connected { email, kept: true }]);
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
            after(&cloud, &[Order::Connect])[1],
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
        assert!(matches!(news[1], News::Connected { .. }), "{news:?}");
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
    }
}
