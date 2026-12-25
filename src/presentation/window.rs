//! The window and its webview. GUI glue: it needs a display, so it is left
//! out of mutation testing and checked by running Notebook.

use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

use gtk::prelude::{FileChooserExt, GtkWindowExt, NativeDialogExt};
use gtk::{FileChooserAction, FileChooserNative, FileFilter, ResponseType};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::unix::WindowExtUnix;
use tao::window::{Window, WindowBuilder};
use wry::http::Response as HttpResponse;
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

use super::i18n::Strings;
use super::ipc::{self, Message};
use super::protocol::{self, SCHEME};
use super::session::{Effect, Session, Watched};
use crate::application::ports::{Archive, NoteStore, Store};
use crate::application::settings::{Language, Settings};
use crate::application::state::{Geometry, State};

/// The size the window opens at, in logical pixels.
const DEFAULT_SIZE: (f64, f64) = (1200.0, 800.0);

/// How long the window waits hidden for the page before it is shown anyway,
/// so that a page that never answers still leaves a window to close.
const REVEAL_ANYWAY: Duration = Duration::from_secs(5);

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

enum UserEvent {
    Page(Message),
    Reveal,
    Changed(Vec<PathBuf>),
    Asked(String),
    ExportTo(PathBuf),
    ImportFrom(PathBuf),
}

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
    on_asked: OnAsked,
) -> Result<(), String> {
    let language = session.language();
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(Strings::new(language).text("app.name"))
        .with_inner_size(LogicalSize::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1))
        .with_visible(false)
        .build(&event_loop)
        .map_err(|error| error.to_string())?;
    if let Some(geometry) = session.window() {
        let screen = window.current_monitor().map(|monitor| {
            let size = monitor.size().to_logical::<i32>(monitor.scale_factor());
            (size.width, size.height)
        });
        let fit = geometry.clamped(screen);
        window.set_inner_size(LogicalSize::new(fit.width, fit.height));
        window.set_maximized(fit.maximized);
    }
    let shell = protocol::shell(language, session.theme(), &protocol::nonce());
    let webview = build_webview(&window, shell, event_loop.create_proxy())
        .map_err(|error| error.to_string())?;
    let late = event_loop.create_proxy();
    thread::spawn(move || {
        thread::sleep(REVEAL_ANYWAY);
        late.send_event(UserEvent::Reveal).ok();
    });
    let asked = event_loop.create_proxy();
    on_asked(Box::new(move |token| {
        asked.send_event(UserEvent::Asked(token)).ok();
    }));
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
            Event::UserEvent(UserEvent::Changed(files)) => session.look(&files),
            Event::UserEvent(UserEvent::ExportTo(file)) => session.export_to(&file),
            Event::UserEvent(UserEvent::ImportFrom(file)) => session.import_from(file),
            Event::UserEvent(UserEvent::Asked(token)) => {
                bring_forward(&window, &token);
                return;
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => session.close(),
                // For what the watcher cannot see, such as the file a link
                // leads to.
                WindowEvent::Focused(true) => session.look_at_all(),
                _ => return,
            },
            _ => return,
        };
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

/// Hands `address` to the desktop, which opens it in the browser. On a thread
/// of its own, since it waits for the helper to end.
fn open_outside(address: String) {
    thread::spawn(move || Command::new("xdg-open").arg(address).status());
}

fn build_webview(
    window: &Window,
    shell: String,
    proxy: EventLoopProxy<UserEvent>,
) -> wry::Result<WebView> {
    let origin = protocol::url("/");
    let builder = WebViewBuilder::new()
        .with_custom_protocol(SCHEME.to_owned(), move |_id, request| {
            let response = protocol::serve(request.uri().path(), &shell);
            HttpResponse::builder()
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
        // The page never leaves itself.
        // `p` in NORMAL pastes, which the page may not do by itself.
        .with_clipboard(true)
        .with_navigation_handler(move |url| url.starts_with(&origin))
        .with_url(protocol::url("/"));
    // Through GTK's own container: wry's generic builder only accepts an X11
    // handle, so it fails on a native Wayland session.
    match window.default_vbox() {
        Some(container) => builder.build_gtk(container),
        None => builder.build_gtk(window.gtk_window()),
    }
}
