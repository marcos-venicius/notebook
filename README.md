# Notebook

<img width="1200" alt="The Notebook window: tabs, the note manager on the left with a private note, and a note with tasks and an image" src="docs/notebook.png" />

A minimalist desktop app for notes. You type Markdown and always see it formatted: there is no
preview to switch to and no source to go back to. Notes are plain `.md` files, in a folder you
choose, and Notebook only saves when you ask.

One small Rust binary for Linux. It draws with the system's own webview: no browser bundled, no account
needed and no telemetry. It uses the network only for an image of the internet that you put in a note and,
if you connect an account, to sync your notes with your own Google Drive.

See it at <https://marcos-venicius.github.io/notebook/>.

## Features

- **Always formatted.** Headings, bold, italic, underline, links, lists, tasks, quotes,
  dividers and code take shape as you type, and the Markdown marks show only where the caret is.
- **Code**, inline or in blocks colored in 14 languages, where `Enter` and `Tab` keep to the
  indentation.
- **Tables** you write in directly: `Tab` goes from cell to cell, a `+` adds a row or a column, and
  a right click inserts, aligns or deletes.
- **A menu of blocks**: type `/` in an empty line, for when you do not recall the mark.
- **Images** show in the note. Paste one, drop it or pick it from the menu, and it is kept in a folder with
  your notes. Those of the internet show too, and can be brought into that folder, if you want them
  offline. Click one to see it over the whole window, and zoom with the wheel.
- **Tabs**, each with its own undo history and zoom.
- **A note manager** (`Ctrl+Shift+E`) to create, rename, move and delete notes and folders. What
  you delete goes to the system's trash.
- **Open a note by its name** (`Ctrl+Space`), with a preview, and **find** text in it (`Ctrl+F`),
  ignoring case and accents.
- **Private notes.** Make a note private and it stays out of sight, in its tab and in the preview,
  until you hold `Alt+L`, and hides again when left alone. It hides the note from a shared screen; it does not encrypt the file.
- **Zoom with no limit.** The text follows the width of the window and, from far away, flows into
  columns side by side, so that a whole note can be seen at once. A button gives the text the whole
  width of the window.
- **Helix keys**, off until you turn them on in the settings: NORMAL, INSERT and SELECT modes, with a short
  list of motions.
- **Sync with Google Drive**, off until you connect an account: the same notes on all your computers
  ([more below](#sync-with-google-drive)).
- **Export and import.** One zip file takes your notes, their folders and your settings to another
  machine. What differs there is asked about, file by file.
- **It opens as you left it**: the tabs, where you were in each note, the manager and the window.
- **Nothing in a file is lost.** Markdown that Notebook does not format, such as HTML, shows as
  text and is written back as it was. A note changed by another program offers to reload.
- **Light and dark themes** (Sereno), following the system or chosen, and the interface in English
  or Brazilian Portuguese.

## Sync with Google Drive

Connect a Google account in the settings, and your notes are the same on all your computers. It is
optional, costs nothing, and there is no server of ours: Notebook talks to Google straight from your
computer.

- **Connecting.** You sign in in the browser, and then Notebook asks whether the account is the right one.
  Nothing is sent before you say so.
- **What goes.** Notes, folders and the images kept with them, to a folder named "Notebook" in your Drive,
  which you may rename or move. Other files stay on the computer. Private notes go too, readable
  there, and are private on all your computers.
- **When.** What you save goes five seconds later. What changed elsewhere comes when Notebook opens or its
  window gets the focus. Without a connection you go on writing, and it goes when it is back.
- **A note changed elsewhere** is updated by itself or, when it is open in a tab, once you click "Reload".
- **A note changed on two computers** is kept twice: that of Drive has the name, and the other becomes a
  copy beside it, as `Shopping (laptop, 2026-12-29).md`.
- **What you delete** goes to the trash, of the system and of Drive. A folder deleted here goes to that of
  Drive with everything in it.
- **Files put in Drive by other ways do not come.** Notebook can only see the files it made there. Put them
  in the notes folder instead.

The [privacy policy](https://marcos-venicius.github.io/notebook/privacy.html) says what is done with the
account, and how to disconnect it and delete what was sent.

A build of your own has the sync only with the credentials of a Google app, given as
`NOTEBOOK_GOOGLE_CLIENT_ID` and `NOTEBOOK_GOOGLE_CLIENT_SECRET` when it is built.

## Install

On Linux, on x86_64:

```sh
curl -fsSL https://github.com/marcos-venicius/notebook/releases/latest/download/install.sh | sh
```

It downloads the latest release, checks it and installs the binary, the icon and a desktop entry under
`~/.local`. Notebook is then in the launcher, and `notebook` runs it from a terminal. To update, run it
again. To install somewhere else, put `PREFIX=/some/folder` before `sh`.

Notebook uses the system's WebKitGTK 4.1, which most desktops have. If yours does not, the script says
so. It is `libwebkit2gtk-4.1-0` on Ubuntu and Debian, `webkit2gtk4.1` on Fedora and `webkit2gtk-4.1` on
Arch. The binary runs on Ubuntu 22.04 and anything as new, and Notebook is tested on Wayland.

To take it all away again, leaving your notes and settings alone:

```sh
curl -fsSL https://github.com/marcos-venicius/notebook/releases/latest/download/uninstall.sh | sh
```

### From the source

Install the development files of WebKitGTK and Rust, through [rustup](https://rustup.rs): the
repository pins the version, which rustup fetches by itself. On Ubuntu:

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libsoup-3.0-dev libdbus-1-dev pkg-config
```

Then, in a clone of this repository, `./install.sh --build` builds and installs it. To try it without
installing: `cargo run --release`.

## Usage

The first run asks where to keep your notes. After that, `F1` explains everything the app does, and
has a search. The shortcuts used most:

| Shortcut                       | Action                       |
| ------------------------------ | ---------------------------- |
| `Ctrl+N` / `Ctrl+W`            | New note / close the tab     |
| `Ctrl+Space`                   | Open a note                  |
| `Ctrl+Shift+E` / `Alt+E`       | Note manager / go to it      |
| `Ctrl+S`                       | Save                         |
| `Alt+L`                        | Lock / unlock the note       |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`  | Next / previous tab          |
| `/`                            | Insert a block               |
| `Ctrl+Enter`                   | Check or uncheck a task      |
| `Ctrl+B` / `Ctrl+I` / `Alt+U`  | Bold / italic / underline    |
| `Ctrl+E` / `Ctrl+K`            | Inline code / link           |
| `Ctrl+F`                       | Find in the note             |
| `Ctrl+D` / `Ctrl+U`            | Half a screen down / up      |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / back to 100% |
| `Alt+W`                        | Full width                   |
| `Ctrl+Q`                       | Close Notebook               |
| `Ctrl+,` / `F1`                | Settings / help              |

`notebook --help` lists all of them. `notebook` hands the terminal back at once; `--foreground` keeps
it attached until the window closes.

Settings are kept in `~/.config/notebook/config.toml`, and how the app was left in
`~/.local/state/notebook/`.

## How it works

Notebook is one binary on [tao](https://github.com/tauri-apps/tao) and
[wry](https://github.com/tauri-apps/wry): a native window holding WebKitGTK, which draws the page.
The page's HTML, CSS, JS and fonts are compiled in. The editor is built on
[CodeMirror 6](https://codemirror.net), whose bundle is kept in the repository.

The page has the text being edited; Rust decides everything about files, folders, tabs and
settings, in layers:

```
presentation    the window, the webview, the messages to and from the page,
     |          and the page itself
application     use cases: open, edit, save, tabs, notes and folders, settings
     |
domain          the rules: names, the tree and its moves, tabs. No I/O, no UI
     ^
infrastructure  note files, the atomic writer, the trash, the folder watcher,
                the settings, the zip of an export
```

Saving is atomic: the note is written in full to a new file, and only then takes the old one's
place, so a crash leaves the old note or the new one, never half of each.

## Development

`REQUIREMENTS.md` says what Notebook does, `CLAUDE.md` how to work on it, `progress.csv` what is
done and what is left, and `CHANGELOG.md` what changed. Every change is tested, its tests are
proven by mutation testing, and the code is formatted and linted at pinned versions:
`scripts/check.sh` runs all of it. Each crate has its reason in `Cargo.toml`.

The npm packages are for development only, and nothing from them reaches the binary:

| Package                       | Why                                                                       |
| ----------------------------- | ------------------------------------------------------------------------- |
| `@biomejs/biome`              | Formats and lints the JS, CSS, HTML, JSON, Markdown and SVG.              |
| `@stryker-mutator/core`       | Mutation testing of the page's JS modules.                                |
| `@stryker-mutator/tap-runner` | Lets Stryker run the `node --test` suite, so no test framework is needed. |

## License

MIT; see `LICENSE`. CodeMirror is MIT, and the fonts, Literata, Inter and JetBrains Mono, are under
the SIL Open Font License; their licenses are beside them.
