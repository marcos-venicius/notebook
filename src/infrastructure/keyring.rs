//! The system's keyring (NFR-10), through the Secret Service that GNOME, KDE and
//! others have on the session bus.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use gio::glib::variant::{ObjectPath, ToVariant};
use gio::glib::{FromVariant, MainContext, Variant};
use gio::{BusType, Cancellable, DBusCallFlags, DBusConnection, DBusSignalFlags};

use crate::application::cloud::Secret;
use crate::application::ports::Vault;

const NAME: &str = "org.freedesktop.secrets";
const SERVICE: &str = "/org/freedesktop/secrets";
const INTERFACE: &str = "org.freedesktop.Secret";

/// What the keyring's own window shows the access as.
const LABEL: &str = "Notebook: Google Drive";

/// What tells the access apart from what others keep.
const ATTRIBUTES: [(&str, &str); 2] = [("application", "notebook"), ("account", "google-drive")];

/// How long the user has to unlock the keyring, when it asks.
const PATIENCE: Duration = Duration::from_secs(120);

/// How long to rest between looks at what the user did.
const REST: Duration = Duration::from_millis(50);

/// What the service gives where there is nothing.
const NONE: &str = "/";

/// A secret as the service has it: the session it is told in, what that takes,
/// the secret and what it is.
type Told = (ObjectPath, Vec<u8>, Vec<u8>, String);

/// The keyring; none when there is no session bus.
#[derive(Debug)]
pub struct Keyring(Option<DBusConnection>);

impl Default for Keyring {
    fn default() -> Self {
        Self(gio::bus_get_sync(BusType::Session, Cancellable::NONE).ok())
    }
}

impl Keyring {
    /// The keyring on this `bus`.
    #[must_use]
    pub const fn on(bus: DBusConnection) -> Self {
        Self(Some(bus))
    }

    /// Calls `method` of the `part` of the service at `path`.
    fn call<T: FromVariant>(
        &self,
        path: &str,
        part: &str,
        method: &str,
        with: &Variant,
    ) -> Result<T, String> {
        self.ask((NAME, path, &format!("{INTERFACE}.{part}")), method, with)
    }

    /// Calls `method` of what is on the bus at a name, a path and an interface.
    fn ask<T: FromVariant>(
        &self,
        (name, path, interface): (&str, &str, &str),
        method: &str,
        with: &Variant,
    ) -> Result<T, String> {
        let bus = self.0.as_ref().ok_or("D-Bus")?;
        let answer = bus.call_sync(
            Some(name),
            path,
            interface,
            method,
            Some(with),
            None,
            DBusCallFlags::NONE,
            -1,
            Cancellable::NONE,
        );
        let answer = answer.map_err(|error| error.message().to_owned())?;
        T::from_variant(&answer).ok_or_else(|| method.to_owned())
    }

    /// Whether there is a keyring on the bus.
    fn is_here(&self) -> bool {
        let bus = "org.freedesktop.DBus";
        let place = (bus, "/org/freedesktop/DBus", bus);
        let owned = self.ask(place, "NameHasOwner", &(NAME,).to_variant());
        owned == Ok((true,))
    }

    /// Lets the user answer what the keyring asks at `prompt`, if anything,
    /// and says whether they agreed.
    fn agreed(&self, prompt: &ObjectPath) -> bool {
        let path = prompt.as_str();
        let Some(bus) = self.0.as_ref().filter(|_| path != NONE) else {
            return path == NONE;
        };
        let context = MainContext::new();
        let wait = || {
            let agreed = Rc::new(Cell::new(None));
            let heard = Rc::clone(&agreed);
            let subscription = bus.signal_subscribe(
                Some(NAME),
                Some(&format!("{INTERFACE}.Prompt")),
                Some("Completed"),
                Some(path),
                None,
                DBusSignalFlags::NONE,
                move |_, _, _, _, _, told| {
                    let dismissed = told.child_value(0).get::<bool>();
                    heard.set(Some(dismissed == Some(false)));
                },
            );
            let asked = self.call::<()>(path, "Prompt", "Prompt", &("",).to_variant());
            let start = Instant::now();
            let is_late = || PATIENCE.saturating_sub(start.elapsed()).is_zero();
            while asked.is_ok() && agreed.get().is_none() && !is_late() {
                context.iteration(false);
                thread::sleep(REST);
            }
            bus.signal_unsubscribe(subscription);
            agreed.get() == Some(true)
        };
        context.with_thread_default(wait).unwrap_or_default()
    }

    /// Unlocks what is at `path`.
    fn unlock(&self, path: &ObjectPath) -> Result<(), String> {
        let with = (vec![path.clone()],).to_variant();
        let (_, prompt): (Vec<ObjectPath>, ObjectPath) =
            self.call(SERVICE, "Service", "Unlock", &with)?;
        self.agreed(&prompt)
            .then_some(())
            .ok_or("locked".to_owned())
    }

    /// Where the access is, and whether it is locked, for each time that it is
    /// kept.
    fn find(&self) -> Result<Vec<(ObjectPath, bool)>, String> {
        let with = (HashMap::from(ATTRIBUTES),).to_variant();
        let (open, locked): (Vec<ObjectPath>, Vec<ObjectPath>) =
            self.call(SERVICE, "Service", "SearchItems", &with)?;
        let open = open.into_iter().map(|item| (item, false));
        let locked = locked.into_iter().map(|item| (item, true));
        Ok(open.chain(locked).collect())
    }

    /// Opens a session, which secrets are told in. They go as they are: no one
    /// but the user is on their session bus.
    fn session(&self) -> Result<ObjectPath, String> {
        let with = ("plain", "".to_variant()).to_variant();
        let (_, session): (Variant, ObjectPath) =
            self.call(SERVICE, "Service", "OpenSession", &with)?;
        Ok(session)
    }

    fn read(&self) -> Result<Option<Secret>, String> {
        let Some((item, locked)) = self.find()?.into_iter().next() else {
            return Ok(None);
        };
        if locked {
            self.unlock(&item)?;
        }
        let with = (self.session()?,).to_variant();
        let ((_, _, secret, _),): (Told,) = self.call(item.as_str(), "Item", "GetSecret", &with)?;
        Ok(String::from_utf8(secret).ok().map(Secret))
    }
}

impl Vault for Keyring {
    fn load(&self) -> Option<Secret> {
        self.read().ok().flatten()
    }

    fn save(&self, secret: &Secret) -> Result<(), String> {
        let with = ("default",).to_variant();
        let (place,): (ObjectPath,) = self.call(SERVICE, "Service", "ReadAlias", &with)?;
        if place.as_str() == NONE {
            return Err("default".to_owned());
        }
        self.unlock(&place)?;
        let about = HashMap::from([
            (format!("{INTERFACE}.Item.Label"), LABEL.to_variant()),
            (
                format!("{INTERFACE}.Item.Attributes"),
                HashMap::from(ATTRIBUTES).to_variant(),
            ),
        ]);
        let told: Told = (
            self.session()?,
            Vec::new(),
            secret.0.as_bytes().to_vec(),
            "text/plain".to_owned(),
        );
        let with = (about, told, true).to_variant();
        let (_, prompt): (ObjectPath, ObjectPath) =
            self.call(place.as_str(), "Collection", "CreateItem", &with)?;
        self.agreed(&prompt)
            .then_some(())
            .ok_or("locked".to_owned())
    }

    fn clear(&self) -> Result<(), String> {
        let items = match self.find() {
            // With no keyring, there is nothing in it.
            Err(_) if !self.is_here() => return Ok(()),
            items => items?,
        };
        for (item, locked) in items {
            if locked {
                self.unlock(&item)?;
            }
            let (prompt,): (ObjectPath,) =
                self.call(item.as_str(), "Item", "Delete", &().to_variant())?;
            if !self.agreed(&prompt) {
                return Err("locked".to_owned());
            }
        }
        Ok(())
    }
}
