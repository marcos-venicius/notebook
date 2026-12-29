//! The window and its webview. GUI glue: it needs a display, so it is left
//! out of mutation testing and checked by running Notebook.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};
use std::{env, fs, process};

use gio::prelude::FileExt;
use gtk::prelude::{FileChooserExt, GtkWindowExt, NativeDialogExt};
use gtk::{Clipboard, FileChooserAction, FileChooserNative, FileFilter, ResponseType};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::unix::WindowExtUnix;
use tao::window::{Window, WindowBuilder};
use webkit2gtk::{DownloadExt, WebViewExt};
use wry::http::Response as HttpResponse;
use wry::{DragDropEvent, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

use super::i18n::Strings;
use super::ipc::{self, Errand, Message, Reply};
use super::protocol::{self, Places, SCHEME};
use super::session::{Effect, Session, Watched};
use crate::application::cloud::{News, Order};
use crate::application::ports::{Archive, NoteStore, Store};
use crate::application::settings::{Language, Settings};
use crate::application::state::{Geometry, State};

/// The size the window opens at, in logical pixels.
const DEFAULT_SIZE: (f64, f64) = (1200.0, 800.0);

/// How long the window waits hidden for the page before it is shown anyway,
/// so that a page that never answers still leaves a window to close.
const REVEAL_ANYWAY: Duration = Duration::from_secs(5);

/// How long closing waits for the notes that are still to be sent (FR-80).
const TIME_TO_SEND: Duration = Duration::from_secs(5);

/// Tells of the files and folders it is given when they change on disk.
pub trait Watch {
    /// Watches these from now on, and no others.
    fn watch(&mut self, watched: Watched);
}

/// Makes a [`Watch`] that calls what it is given with the paths that changed,
/// from any thread; none when the system cannot watch files.
pub type MakeWatch = fn(Box<dyn Fn(Vec<PathBuf>) + Send>) -> Option<Box<dyn Watch>>;

/// Calls what it is given, from a thread of its own, each time Notebook is
/// asked for again (FR-58), with the token that lets it come to the front.
pub type OnAsked = Box<dyn FnOnce(Box<dyn Fn(String) + Send>) + Send>;

/// Has things done about the user's Google account.
pub type Cloud = Box<dyn Fn(Order)>;

/// Makes a [`Cloud`] that tells what happens from any thread; none for a
/// Notebook that has no sync.
pub type MakeCloud = Box<dyn FnOnce(Box<dyn Fn(News) + Send>) -> Option<Cloud>>;

/// Reads the file of an image that a note has.
pub type ReadImage = fn(&Path) -> io::Result<Vec<u8>>;

enum UserEvent {
    Page(Message),
    Reveal,
    Changed(Vec<PathBuf>),
    Asked(String),
    Cloud(News),
    /// Closing waited long enough.
    Leave,
    ExportTo(PathBuf),
    ImportFrom(PathBuf),
    /// Files were dropped, at this place of the page.
    Dropped(Vec<PathBuf>, (i32, i32)),
    /// Image files to bring in.
    Files(Errand, Vec<PathBuf>),
    /// Images to bring in, or why they did not come.
    Images(Errand, Result<Vec<Vec<u8>>, String>),
}

/// What an image may be copied as, the best first.
const COPIED: [&str; 5] = [
    "image/png",
    "image/svg+xml",
    "image/webp",
    "image/gif",
    "image/jpeg",
];

/// Opens the window and runs until it is closed.
///
/// # Errors
///
/// When the window or its webview cannot be made, with the reason.
pub fn run<
    S: NoteStore + 'static,
    C: Store<Settings> + 'static,
    M: Store<State> + 'static,
    A: Archive + 'static,
>(
    mut session: Session<S, C, M, A>,
    make_watch: MakeWatch,
    read_image: ReadImage,
    (on_asked, make_cloud): (OnAsked, MakeCloud),
) -> Result<(), String> {
    let language = session.language();
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let window = make_window(&event_loop, language, session.window())?;
    let shell = protocol::shell(language, session.theme(), &protocol::nonce());
    let places = Arc::new(Mutex::new(session.places()));
    let images = (Arc::clone(&places), read_image);
    let webview = build_webview(&window, shell, images, event_loop.create_proxy())
        .map_err(|error| error.to_string())?;
    // Shows the window after a while, whatever the page does.
    later(event_loop.create_proxy(), REVEAL_ANYWAY, UserEvent::Reveal);
    let asked = event_loop.create_proxy();
    on_asked(Box::new(move |token| {
        asked.send_event(UserEvent::Asked(token)).ok();
    }));
    let news = event_loop.create_proxy();
    let cloud = make_cloud(Box::new(move |it| {
        news.send_event(UserEvent::Cloud(it)).ok();
    }));
    if cloud.is_some() {
        session.offer_sync();
    }
    let changes = event_loop.create_proxy();
    let mut watch = make_watch(Box::new(move |files| {
        changes.send_event(UserEvent::Changed(files)).ok();
    }));
    let mut watched = Watched::default();
    let picks = event_loop.create_proxy();
    // The file dialog lives as long as something holds it.
    let mut dialog = None;
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let effects = match event {
            Event::UserEvent(UserEvent::Page(message)) => {
                // The page also tells of the window's changes with this one.
                if matches!(message, Message::Remember { .. }) && !window.is_minimized() {
                    session.resized(size_of(&window));
                }
                session.receive(message)
            }
            Event::UserEvent(UserEvent::Reveal) => vec![Effect::Reveal],
            Event::UserEvent(UserEvent::Asked(token)) => {
                session.stay();
                window.set_visible(true);
                bring_forward(&window, &token);
                return;
            }
            Event::UserEvent(event) => hear(&mut session, event),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => session.close(),
                // For what the watcher cannot see, such as the file a link
                // leads to.
                WindowEvent::Focused(true) => session.return_to(),
                _ => return,
            },
            _ => return,
        };
        *places.lock().unwrap_or_else(PoisonError::into_inner) = session.places();
        let language = session.language();
        let mut carry_out = |effect: Effect| match effect {
            Effect::Tell(reply) => {
                webview.evaluate_script(&reply.script()).ok();
            }
            Effect::Reveal => {
                if !window.is_visible() {
                    window.set_visible(true);
                    webview.focus().ok();
                }
            }
            Effect::Browse(address) => open_outside(address),
            Effect::PickExport => {
                dialog = Some(pick(&window, language, true, picks.clone()));
            }
            Effect::PickImport => {
                dialog = Some(pick(&window, language, false, picks.clone()));
            }
            Effect::ReadClipboard(errand) => read_clipboard(errand, picks.clone()),
            Effect::PickImages(errand) => {
                dialog = Some(pick_images(&window, language, errand, picks.clone()));
            }
            Effect::Download(address, errand) => {
                download(&webview, &address, errand, &picks);
            }
            Effect::Cloud(order) => {
                if let Some(cloud) = &cloud {
                    cloud(order);
                }
            }
            Effect::Linger => {
                window.set_visible(false);
                later(picks.clone(), TIME_TO_SEND, UserEvent::Leave);
            }
            Effect::Exit => *control_flow = ControlFlow::Exit,
        };
        effects.into_iter().for_each(&mut carry_out);
        // What came into a new folder before it was watched is looked for
        // after, and may be another folder.
        while session.watched() != watched {
            watched = session.watched();
            if let Some(watch) = &mut watch {
                watch.watch(watched.clone());
            }
            session.look_at_all().into_iter().for_each(&mut carry_out);
        }
    })
}

/// The window, still hidden, with the size it had.
fn make_window(
    event_loop: &EventLoop<UserEvent>,
    language: Language,
    geometry: Option<Geometry>,
) -> Result<Window, String> {
    let window = WindowBuilder::new()
        .with_title(Strings::new(language).text("app.name"))
        .with_inner_size(LogicalSize::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1))
        .with_visible(false)
        .build(event_loop)
        .map_err(|error| error.to_string())?;
    if let Some(geometry) = geometry {
        bring_back(&window, geometry);
    }
    Ok(window)
}

/// What there is to do about an event from outside the page.
fn hear<S: NoteStore, C: Store<Settings>, M: Store<State>, A: Archive>(
    session: &mut Session<S, C, M, A>,
    event: UserEvent,
) -> Vec<Effect> {
    match event {
        UserEvent::Changed(files) => session.look(&files),
        UserEvent::Cloud(news) => session.hear(news),
        UserEvent::Leave => session.leave(),
        UserEvent::ExportTo(file) => session.export_to(&file),
        UserEvent::ImportFrom(file) => session.import_from(file),
        UserEvent::Dropped(files, (x, y)) => vec![Effect::Tell(Reply::Dropped { files, x, y })],
        UserEvent::Files(errand, files) => session.bring_files(errand, &files),
        UserEvent::Images(errand, images) => session.bring(errand, images),
        UserEvent::Page(_) | UserEvent::Reveal | UserEvent::Asked(_) => Vec::new(),
    }
}

/// Has `event` happen after a `time`.
fn later(proxy: EventLoopProxy<UserEvent>, time: Duration, event: UserEvent) {
    thread::spawn(move || {
        thread::sleep(time);
        proxy.send_event(event).ok();
    });
}

/// Gives the window the size it had, as far as the screen lets it.
fn bring_back(window: &Window, geometry: Geometry) {
    let screen = window.current_monitor().map(|monitor| {
        let size = monitor.size().to_logical::<i32>(monitor.scale_factor());
        (size.width, size.height)
    });
    let fit = geometry.clamped(screen);
    window.set_inner_size(LogicalSize::new(fit.width, fit.height));
    window.set_maximized(fit.maximized);
}

/// The window's size, as it takes it back.
fn size_of(window: &Window) -> Geometry {
    let (width, height) = window.gtk_window().size();
    Geometry {
        width,
        height,
        maximized: window.is_maximized(),
    }
}

/// Shows the window over the others. On Wayland, only `token`, which the
/// launcher gave to the one it started, lets it.
fn bring_forward(window: &Window, token: &str) {
    let window = window.gtk_window();
    if !token.is_empty() {
        window.set_startup_id(token);
    }
    window.deiconify();
    window.present();
}

/// Shows the system's dialog to pick the file to export to, or to import, and
/// sends what the user picks.
fn pick(
    window: &Window,
    language: Language,
    exporting: bool,
    picks: EventLoopProxy<UserEvent>,
) -> FileChooserNative {
    let strings = Strings::new(language);
    let (title, accept, action) = if exporting {
        ("export.title", "export.accept", FileChooserAction::Save)
    } else {
        ("import.title", "import.accept", FileChooserAction::Open)
    };
    let dialog = FileChooserNative::new(
        Some(strings.text(title)),
        Some(window.gtk_window()),
        action,
        Some(strings.text(accept)),
        Some(strings.text("close.cancel")),
    );
    dialog.set_modal(true);
    let filter = FileFilter::new();
    filter.set_name(Some(strings.text("export.filter")));
    filter.add_pattern("*.zip");
    dialog.add_filter(filter);
    if exporting {
        dialog.set_do_overwrite_confirmation(true);
        dialog.set_current_name("notebook.zip");
    }
    dialog.connect_response(move |dialog, response| {
        if response == ResponseType::Accept
            && let Some(file) = dialog.filename()
        {
            let picked = if exporting {
                UserEvent::ExportTo(file)
            } else {
                UserEvent::ImportFrom(file)
            };
            picks.send_event(picked).ok();
        }
    });
    dialog.show();
    dialog
}

/// Shows the system's dialog to pick image files, and sends what is picked.
fn pick_images(
    window: &Window,
    language: Language,
    errand: Errand,
    picks: EventLoopProxy<UserEvent>,
) -> FileChooserNative {
    let strings = Strings::new(language);
    let dialog = FileChooserNative::new(
        Some(strings.text("image.title")),
        Some(window.gtk_window()),
        FileChooserAction::Open,
        Some(strings.text("image.accept")),
        Some(strings.text("close.cancel")),
    );
    dialog.set_modal(true);
    dialog.set_select_multiple(true);
    let filter = FileFilter::new();
    filter.set_name(Some(strings.text("image.filter")));
    for kind in COPIED {
        filter.add_mime_type(kind);
    }
    dialog.add_filter(filter);
    dialog.connect_response(move |dialog, response| {
        if response == ResponseType::Accept {
            let files = UserEvent::Files(errand.clone(), dialog.filenames());
            picks.send_event(files).ok();
        }
    });
    dialog.show();
    dialog
}

/// Sends the files that were copied or, with none, the image that was.
fn read_clipboard(errand: Errand, proxy: EventLoopProxy<UserEvent>) {
    let clipboard = Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    clipboard.request_uris(move |clipboard, uris| {
        let files = uris.iter().map(|uri| gio::File::for_uri(uri).path());
        let files: Vec<PathBuf> = files.flatten().collect();
        if files.is_empty() {
            read_copied(clipboard, &COPIED, errand, proxy);
        } else {
            proxy.send_event(UserEvent::Files(errand, files)).ok();
        }
    });
}

/// Sends the image that was copied, as the first of `kinds` it can be had as.
fn read_copied(
    clipboard: &Clipboard,
    kinds: &'static [&'static str],
    errand: Errand,
    proxy: EventLoopProxy<UserEvent>,
) {
    let Some((kind, others)) = kinds.split_first() else {
        return;
    };
    let kind = gtk::gdk::Atom::intern(kind);
    clipboard.request_contents(&kind, move |clipboard, data| {
        let bytes = data.data();
        if bytes.is_empty() {
            read_copied(clipboard, others, errand, proxy);
        } else {
            let images = UserEvent::Images(errand, Ok(vec![bytes]));
            proxy.send_event(images).ok();
        }
    });
}

/// Gets the image at `address`, and sends it. It is written to a file of the
/// system's temporary folder, which is where the webview puts what it gets.
fn download(webview: &WebView, address: &str, errand: Errand, proxy: &EventLoopProxy<UserEvent>) {
    let Some(download) = webview.webview().download_uri(address) else {
        return;
    };
    let problem = Rc::new(RefCell::new(None));
    let failed = Rc::clone(&problem);
    download.connect_failed(move |_, error| {
        *failed.borrow_mut() = Some(error.message().to_owned());
    });
    let proxy = proxy.clone();
    // It ends with this after failing too.
    download.connect_finished(move |download| {
        let file = download.destination().map(|file| {
            let path = file.strip_prefix("file://").unwrap_or(&file);
            PathBuf::from(path)
        });
        let read = file.as_ref().map_or(Ok(Vec::new()), fs::read);
        if let Some(file) = file {
            fs::remove_file(file).ok();
        }
        let image = match problem.take() {
            Some(reason) => Err(reason),
            None => read
                .map(|bytes| vec![bytes])
                .map_err(|error| error.to_string()),
        };
        proxy
            .send_event(UserEvent::Images(errand.clone(), image))
            .ok();
    });
}

/// A new file in the system's temporary folder.
fn temporary() -> PathBuf {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = now.unwrap_or_default().as_nanos();
    env::temp_dir().join(format!("notebook-{}-{now}", process::id()))
}

/// Hands `address` to the desktop, which opens it in the browser. On a thread
/// of its own, since it waits for the helper to end.
fn open_outside(address: String) {
    thread::spawn(move || Command::new("xdg-open").arg(address).status());
}

fn build_webview(
    window: &Window,
    shell: String,
    (places, read_image): (Arc<Mutex<Places>>, ReadImage),
    proxy: EventLoopProxy<UserEvent>,
) -> wry::Result<WebView> {
    let origin = protocol::url("/");
    let drops = proxy.clone();
    let builder = WebViewBuilder::new()
        .with_custom_protocol(SCHEME.to_owned(), move |_id, request| {
            let uri = request.uri();
            let is_image = uri.path() == "/image";
            let response = if is_image {
                let places = places.lock().unwrap_or_else(PoisonError::into_inner).clone();
                protocol::image(uri.query().unwrap_or_default(), &places, read_image)
            } else {
                protocol::serve(uri.path(), &shell)
            };
            let mut answer = HttpResponse::builder();
            if is_image {
                answer = answer.header("Content-Security-Policy", protocol::IMAGE_POLICY);
            }
            answer
                .status(response.status)
                .header("Content-Type", response.mime)
                .header("Cache-Control", "no-store")
                .body(response.body)
                .unwrap_or_default()
        })
        .with_ipc_handler(move |request| {
            if let Some(message) = ipc::decode(request.body()) {
                proxy.send_event(UserEvent::Page(message)).ok();
            }
        })
        .with_drag_drop_handler(move |event| {
            if let DragDropEvent::Drop { paths, position } = event {
                drops.send_event(UserEvent::Dropped(paths, position)).ok();
                return true;
            }
            false
        })
        .with_download_started_handler(|_, file| {
            *file = temporary();
            true
        })
        // `p` in NORMAL pastes, which the page may not do by itself.
        .with_clipboard(true)
        // The page never leaves itself.
        .with_navigation_handler(move |url| url == origin)
        .with_url(protocol::url("/"));
    // Through GTK's own container: wry's generic builder only accepts an X11
    // handle, so it fails on a native Wayland session.
    match window.default_vbox() {
        Some(container) => builder.build_gtk(container),
        None => builder.build_gtk(window.gtk_window()),
    }
}
