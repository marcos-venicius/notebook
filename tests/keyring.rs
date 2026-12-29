//! The keyring, against a Secret Service of the tests' own on a bus of their
//! own: the user's is never reached.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard};
use std::{env, fs, process, thread};

use gio::glib::variant::ObjectPath;
use gio::glib::{MainContext, MainLoop, ToVariant, Variant};
use gio::{
    BusNameOwnerFlags, Cancellable, DBusCallFlags, DBusConnection, DBusConnectionFlags,
    DBusMethodInvocation, DBusNodeInfo,
};
use notebook::application::cloud::Secret;
use notebook::application::ports::Vault;
use notebook::infrastructure::keyring::Keyring;

const INTERFACES: &str = r#"<node>
<interface name="org.freedesktop.Secret.Service">
<method name="OpenSession"><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="v" direction="out"/><arg type="o" direction="out"/></method>
<method name="SearchItems"><arg type="a{ss}" direction="in"/><arg type="ao" direction="out"/><arg type="ao" direction="out"/></method>
<method name="Unlock"><arg type="ao" direction="in"/><arg type="ao" direction="out"/><arg type="o" direction="out"/></method>
<method name="ReadAlias"><arg type="s" direction="in"/><arg type="o" direction="out"/></method>
</interface>
<interface name="org.freedesktop.Secret.Collection">
<method name="CreateItem"><arg type="a{sv}" direction="in"/><arg type="(oayays)" direction="in"/><arg type="b" direction="in"/><arg type="o" direction="out"/><arg type="o" direction="out"/></method>
</interface>
<interface name="org.freedesktop.Secret.Item">
<method name="GetSecret"><arg type="o" direction="in"/><arg type="(oayays)" direction="out"/></method>
<method name="Delete"><arg type="o" direction="out"/></method>
</interface>
<interface name="org.freedesktop.Secret.Prompt">
<method name="Prompt"><arg type="s" direction="in"/></method>
</interface>
</node>"#;

/// A bus that starts nothing by itself. `--session` would start the user's own
/// keyring when asked for one, and the tests would then write to it.
const BUS: &str = r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
<listen>unix:tmpdir=/tmp</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>
</busconfig>"#;

/// What the service has, and how the user answers it.
#[derive(Debug, Default)]
struct Safe {
    /// The secret kept, with its label and what tells it apart.
    kept: Option<(Vec<u8>, String, HashMap<String, String>)>,
    locked: bool,
    /// Whether the user lets it do what it asks about.
    agrees: bool,
    /// Whether it asks before it keeps or deletes too.
    wary: bool,
    /// Where things are kept; none when there is no such place.
    place: Option<&'static str>,
    asked: usize,
    /// How many more times the same is kept.
    others: usize,
    /// What goes wrong each time that it is asked for something.
    fault: Option<&'static str>,
}

struct Bus {
    daemon: Child,
    address: String,
    safe: Arc<Mutex<Safe>>,
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.daemon.kill().ok();
        self.daemon.wait().ok();
    }
}

fn connect(address: &str) -> DBusConnection {
    let flags =
        DBusConnectionFlags::AUTHENTICATION_CLIENT | DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
    DBusConnection::for_address_sync(address, flags, None, Cancellable::NONE).unwrap()
}

fn path(text: &str) -> ObjectPath {
    ObjectPath::try_from(text).unwrap()
}

/// The answer to `method`, asked `with` this.
fn answer(safe: &mut Safe, method: &str, with: &Variant) -> Variant {
    let item = path("/item");
    let prompt = |asks: bool| path(if asks { "/prompt" } else { "/" });
    match method {
        "OpenSession" => {
            assert_eq!(with.child_value(0).str(), Some("plain"));
            ("".to_variant().to_variant(), path("/session")).to_variant()
        }
        "SearchItems" => {
            let wanted: HashMap<String, String> = with.child_value(0).get().unwrap();
            let found = safe.kept.iter().any(|(_, _, about)| *about == wanted);
            let items = vec![item; if found { 1 + safe.others } else { 0 }];
            if safe.locked {
                (Vec::<ObjectPath>::new(), items).to_variant()
            } else {
                (items, Vec::<ObjectPath>::new()).to_variant()
            }
        }
        "Unlock" => (Vec::<ObjectPath>::new(), prompt(safe.locked)).to_variant(),
        "ReadAlias" => {
            assert_eq!(with.child_value(0).str(), Some("default"));
            (path(safe.place.unwrap_or("/")),).to_variant()
        }
        "CreateItem" => {
            let about = with.child_value(0);
            let about: HashMap<String, Variant> = about.get().unwrap();
            let told = with.child_value(1);
            assert_eq!(told.child_value(0).get(), Some(path("/session")));
            assert_eq!(with.child_value(2).get(), Some(true));
            if !safe.wary || safe.agrees {
                safe.kept = Some((
                    told.child_value(2).get().unwrap(),
                    about["org.freedesktop.Secret.Item.Label"].get().unwrap(),
                    about["org.freedesktop.Secret.Item.Attributes"]
                        .get()
                        .unwrap(),
                ));
            }
            (item, prompt(safe.wary)).to_variant()
        }
        "GetSecret" => {
            let (secret, ..) = safe.kept.clone().unwrap();
            ((path("/session"), Vec::<u8>::new(), secret, "text/plain"),).to_variant()
        }
        "Delete" => {
            if !safe.wary || safe.agrees {
                if safe.others == 0 {
                    safe.kept = None;
                }
                safe.others = safe.others.saturating_sub(1);
            }
            (prompt(safe.wary),).to_variant()
        }
        "Prompt" => {
            safe.asked += 1;
            safe.locked &= !safe.agrees;
            ().to_variant()
        }
        _ => unreachable!("{method}"),
    }
}

fn serve(bus: &DBusConnection, safe: &Arc<Mutex<Safe>>) {
    let node = DBusNodeInfo::for_xml(INTERFACES).unwrap();
    let objects = [
        ("/org/freedesktop/secrets", "Service"),
        ("/place", "Collection"),
        ("/item", "Item"),
        ("/prompt", "Prompt"),
    ];
    for (object, part) in objects {
        let safe = Arc::clone(safe);
        let interface = format!("org.freedesktop.Secret.{part}");
        let interface = node.lookup_interface(&interface).unwrap();
        let on_call = move |bus: DBusConnection,
                            _: &str,
                            object: &str,
                            interface: &str,
                            method: &str,
                            with: Variant,
                            call: DBusMethodInvocation| {
            let mut safe = safe.lock().unwrap();
            if let Some(fault) = safe.fault {
                call.return_dbus_error("org.example.Broken", fault);
                return;
            }
            let answer = answer(&mut safe, method, &with);
            call.return_value(Some(&answer));
            if method == "Prompt" {
                let told = (!safe.agrees, "".to_variant().to_variant()).to_variant();
                bus.emit_signal(None, object, interface, "Completed", Some(&told))
                    .unwrap();
            }
        };
        bus.register_object(
            object,
            &interface,
            on_call,
            |_, _, _, _, _| ().to_variant(),
            |_, _, _, _, _, _| false,
        )
        .unwrap();
    }
}

impl Bus {
    /// A bus with nothing on it.
    fn bare() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let config = env::temp_dir().join(format!("notebook-bus-{}-{made}", process::id()));
        fs::write(&config, BUS).unwrap();
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut address = String::new();
        let said = daemon.stdout.take().unwrap();
        BufReader::new(said).read_line(&mut address).unwrap();
        fs::remove_file(config).unwrap();
        Self {
            daemon,
            address: address.trim().to_owned(),
            safe: Arc::default(),
        }
    }

    /// A bus with a keyring, whose user agrees with everything.
    fn new() -> Self {
        let it = Self::bare();
        it.safe().agrees = true;
        it.safe().place = Some("/place");
        let (ready, is_ready) = channel();
        let (address, safe) = (it.address.clone(), Arc::clone(&it.safe));
        thread::spawn(move || {
            let context = MainContext::new();
            let run = || {
                let bus = connect(&address);
                bus.set_exit_on_close(false);
                serve(&bus, &safe);
                let flags = BusNameOwnerFlags::NONE.bits();
                bus.call_sync(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "RequestName",
                    Some(&("org.freedesktop.secrets", flags).to_variant()),
                    None,
                    DBusCallFlags::NONE,
                    -1,
                    Cancellable::NONE,
                )
                .unwrap();
                ready.send(()).unwrap();
                MainLoop::new(Some(&context), false).run();
            };
            context.with_thread_default(run).unwrap();
        });
        is_ready.recv().unwrap();
        it
    }

    fn safe(&self) -> MutexGuard<'_, Safe> {
        self.safe.lock().unwrap()
    }

    fn keyring(&self) -> Keyring {
        let bus = connect(&self.address);
        bus.set_exit_on_close(false);
        Keyring::on(bus)
    }
}

fn secret(text: &str) -> Secret {
    Secret(text.to_owned())
}

#[test]
fn what_is_kept_is_given_back_until_it_is_forgotten() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    assert_eq!(keyring.load(), None);
    assert_eq!(keyring.clear(), Ok(()));
    keyring.save(&secret("one")).unwrap();
    keyring.save(&secret("two")).unwrap();
    assert_eq!(keyring.load(), Some(secret("two")));
    let (_, label, about) = bus.safe().kept.clone().unwrap();
    assert_eq!(label, "Notebook: Google Drive");
    let expected = [("application", "notebook"), ("account", "google-drive")];
    let expected = expected.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(about, HashMap::from(expected));
    assert_eq!(keyring.clear(), Ok(()));
    assert_eq!(keyring.load(), None);
    assert_eq!(bus.safe().asked, 0);
}

#[test]
fn what_is_kept_more_than_once_is_all_forgotten() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    keyring.save(&secret("one")).unwrap();
    bus.safe().others = 2;
    assert_eq!(keyring.clear(), Ok(()));
    assert!(bus.safe().kept.is_none());
}

#[test]
fn a_keyring_that_does_not_answer_is_said() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    keyring.save(&secret("one")).unwrap();
    bus.safe().fault = Some("broken");
    assert!(keyring.clear().unwrap_err().contains("broken"));
    assert_eq!(keyring.load(), None);
}

#[test]
fn a_locked_keyring_asks_the_user() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    bus.safe().locked = true;
    keyring.save(&secret("one")).unwrap();
    assert_eq!(bus.safe().asked, 1);
    bus.safe().locked = true;
    assert_eq!(keyring.load(), Some(secret("one")));
    assert_eq!(bus.safe().asked, 2);
    bus.safe().locked = true;
    assert_eq!(keyring.clear(), Ok(()));
    assert_eq!(bus.safe().asked, 3);
    assert!(bus.safe().kept.is_none());
}

#[test]
fn one_that_stays_locked_gives_and_takes_nothing() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    keyring.save(&secret("one")).unwrap();
    bus.safe().locked = true;
    bus.safe().agrees = false;
    let locked = Err("locked".to_owned());
    assert_eq!(keyring.load(), None);
    assert_eq!(keyring.save(&secret("two")), locked);
    assert_eq!(keyring.clear(), locked);
    assert_eq!(bus.safe().kept.clone().unwrap().0, b"one");
}

#[test]
fn one_that_asks_about_each_change_is_waited_for() {
    let bus = Bus::new();
    let keyring = bus.keyring();
    bus.safe().wary = true;
    keyring.save(&secret("one")).unwrap();
    bus.safe().agrees = false;
    let locked = Err("locked".to_owned());
    assert_eq!(keyring.save(&secret("two")), locked);
    assert_eq!(keyring.clear(), locked);
    assert_eq!(keyring.load(), Some(secret("one")));
    bus.safe().agrees = true;
    assert_eq!(keyring.clear(), Ok(()));
    assert_eq!(keyring.load(), None);
}

#[test]
fn with_no_keyring_nothing_is_kept() {
    let bare = Bus::bare();
    let empty = Bus::new();
    empty.safe().place = None;
    for keyring in [bare.keyring(), empty.keyring()] {
        assert_ne!(keyring.save(&secret("one")).unwrap_err(), "");
        assert_eq!(keyring.load(), None);
        assert_eq!(keyring.clear(), Ok(()));
    }
    assert!(empty.safe().kept.is_none());
}
