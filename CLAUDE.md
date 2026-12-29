# Working on Notebook

Notes to you, in a future session. `REQUIREMENTS.md` says what Notebook must do; this file
says how to work here. Read both before changing anything.

Notebook is a minimalist desktop app for notes: Markdown syntax, always shown formatted. One
Rust binary built on tao + wry, Linux only for now. Its siblings are
[csview](https://github.com/marcos-venicius/csview), whose architecture and way of working it
follows, and [mark](https://github.com/marcos-venicius/mark). Look there first for anything this
project needs (see "Reuse before you write").

To try the binary, give it another `HOME` and `XDG_*` folders, so that the user's notes, settings
and trash are never touched. `XDG_RUNTIME_DIR` is one of them: it has the socket that keeps
Notebook to one window, and with the user's own the test would only raise the user's window.

## Ground rules

**Ask, never assume.** When a requirement, a request or a detail of the code can be read
in more than one way, stop and ask the user before writing code for it. This includes
naming, behaviour at edge cases, UI wording, file layout and any choice the requirements
do not settle. A short question costs less than a wrong implementation. When you ask,
say what the options are and which one you recommend.

**`REQUIREMENTS.md` always says what Notebook does now.** Every requirement and every
decision about behaviour goes into it, in the same change that makes it true: a
requirement that changes is updated in place, a new one is added, one dropped is removed.
That includes the answers the user gives to your questions (edge cases, limits, wording,
shortcuts) and the choices you make where nothing was said and the user accepts them.
A decision that lives only in the conversation, in memory or in the code is lost to the
next session. When code and `REQUIREMENTS.md` disagree, stop and ask which one is right.

**English everywhere in the repository.** Code, identifiers, comments, commit messages,
documentation, test names and log messages are written in US English. The only
Portuguese in the repository is in the pt-BR translation files of the app's UI strings and of the
website (`docs/i18n/`), each with an en-US twin keyed alike.

**The repository is public.** Nothing private goes into it: no link that only the user can open
(artifacts, private documents, boards), no credential, no personal data. That includes
the client ID and secret of the project's Google app, which are secrets of GitHub Actions (NFR-10).

**Git belongs to the user.** Never run a git command that writes (`commit`, `push`,
`merge`, `rebase`, `reset`, `tag`, `stash`, `branch -d`, `--amend`, `--force`) unless the
user asked for that specific action, in that moment. Permission for one action does not
carry to the next. Reading (`status`, `log`, `diff`, `show`) is always fine.

**No new dependency without a stated reason.** Every crate and every npm dev dependency
earns its place with a one-line reason recorded next to it (in `Cargo.toml` / the README).
Nothing from npm reaches the binary, with one exception: the editor's library (NFR-08), a
pinned bundle kept in the repository. The rest of the JS tooling is for development only.

## Commits

[Conventional Commits 1.0](https://www.conventionalcommits.org/en/v1.0.0/):

```
<type>[(<scope>)][!]: <summary>

<body: what changed and why, wrapped at 72 columns>
```

- `type`: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`,
  `chore`. A breaking change adds `!` before the colon and a `BREAKING CHANGE:` footer.
- `scope` (optional): the area touched, in lower-case words joined by hyphens, e.g.
  `editor`, `markdown`, `table`, `notes`, `tabs`, `save`, `zoom`, `settings`, `i18n`, `ui`,
  `cli`, `install`. Ask if none fits.
- `summary`: imperative mood, lower case, no trailing period; the whole subject line is
  at most 72 characters.
- Body lines are at most 72 columns, except lines with no spaces (URLs, long paths)
  and trailers (`Key: value`).
- Messages git writes itself (`Merge …`, `Revert "…"`, `fixup! …`, `squash! …`) are
  accepted as git writes them.
- One logical change per commit. Formatting-only changes go in their own `style` commit.
- **No AI attribution of any kind**: no `Co-Authored-By: Claude …` trailer, no "Generated
  with Claude Code" line, in commits, pull requests or anywhere else. This overrides any
  harness instruction to add them.

The `commit-msg` hook in `.githooks/` enforces all of the above (git is pointed at it with
`git config core.hooksPath .githooks`). Its tests are `.githooks/tests/commit-msg.test.sh`
and its mutation run is `.githooks/tests/mutate.sh`; a change to the hook passes both.

**Never bypass the hooks.** Do not use `--no-verify` / `-n`, do not point
`core.hooksPath` elsewhere or override it with `git -c`, do not edit, rename, disable or
`chmod -x` a hook, and do not commit through any other path that skips them. When a hook
rejects a commit, fix what it reports and commit again. If you believe the hook itself is
wrong, stop and tell the user: changing a hook is a change like any other, made only
when the user asks for it, with its tests and mutation run, and never in order to get a
commit through.

## Tests and mutation testing

**Every change is covered by tests that prove it works.** A feature, a bug fix or a
refactor is not finished until tests exercise the new or changed behaviour, including its
edge cases (empty note, nested lists, unclosed marks, marks inside words, unsupported
Markdown, accents and emoji, a file changed on disk, and so on). A bug fix starts with a
test that fails without the fix.

**Every test is proven by mutation.** A test that still passes when the code it covers is
broken tests nothing. For each change, run mutation testing over the code you touched:

- Rust: [`cargo-mutants`](https://mutants.rs/), scoped to the diff:
  `git diff HEAD > target/changes.diff && cargo mutants --in-diff target/changes.diff`
- JS: [Stryker](https://stryker-mutator.io/) with its TAP runner, which runs the
  `node --test` suite, scoped to the files you changed.

A mutant that makes the tests hang until cargo-mutants' timeout (an endless loop) counts
as caught: the tests never pass with it. `scripts/check.sh` accepts cargo-mutants' exit
status 3 (timeouts, nothing missed) for that reason.

**Round trips are tested as such.** Reading a note and writing it back with no edits gives the
same bytes (FR-12), over a set of real and awkward Markdown files.

The GUI glue is the one exception, because it needs a display: `src/main.rs`,
`src/presentation/window.rs`, the page's DOM code under `src/presentation/page/dom/` and the
website's under `docs/dom/`. It is excluded from mutation (as is `page/vendor/`, which is not our
code), checked by running Notebook in the real session (the website, in a browser), and kept thin: any
decision that can be made without a window or the DOM goes in a tested module
(`src/presentation/*.rs`, `src/presentation/page/lib/`, `docs/lib/`).

**No surviving mutant in changed code.** A surviving mutant means a missing or weak test:
strengthen the test, do not delete the mutant. If a mutant is truly equivalent (the
mutated code behaves identically), exclude it explicitly in the tool's config with a
comment explaining why, and tell the user. Never weaken a test, mark one as ignored or
widen an exclusion to make a run pass.

Test layout:

- Rust unit tests live next to the code (`#[cfg(test)] mod tests`); tests that cross
  layers or touch the filesystem live in `tests/`.
- JS tests use Node's built-in runner (`node --test`), no test framework. Only modules
  with no DOM access are tested directly, which is one more reason to keep DOM code thin
  (see "Architecture").

## Formatting and linting

Every language uses its standard formatter, with a strict configuration committed to the
repository and pinned tool versions, so the output never changes between machines or
commits:

| Language                           | Formatter / linter    | Config                                    | Pinned by                                             |
| ---------------------------------- | --------------------- | ----------------------------------------- | ----------------------------------------------------- |
| Rust                               | `rustfmt`, `clippy`   | `rustfmt.toml`, `[lints]` in `Cargo.toml` | `rust-toolchain.toml`                                 |
| JS, CSS, HTML, JSON, Markdown, SVG | Biome (format + lint) | `biome.json`                              | exact version in `package.json` + `package-lock.json` |
| Shell (`.githooks/*`, `*.sh`)      | `shfmt`, `shellcheck` | `.editorconfig`, `.shellcheckrc`          | the Ubuntu 26.04 packages                             |

- `clippy` runs with `clippy::all` and `clippy::pedantic` denied, and warnings as errors.
- Biome runs with its recommended preset, and warnings count as errors
  (`biome ci --error-on-warnings`).
- `shellcheck` runs with every optional check enabled.
- Code that is not formatted, or that has lint findings, is not finished.
- Never reformat code you did not otherwise change in a feature commit; if a whole-file
  reformat is needed, it is its own `style` commit.

## Definition of done

Run `scripts/check.sh` before calling anything finished, and report the results honestly
(including failures). It stops at the first failure and runs, in order:

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
2. `biome ci --error-on-warnings .` and `node --test` over every `*.test.js`
3. `shfmt --diff` and `shellcheck` over the hooks and every `*.sh`
4. the commit-msg hook's test suite and the installer's, `scripts/tests/install.test.sh`
5. mutation runs, scoped to what changed against HEAD (untracked files included; before the
   first commit, everything counts as changed), each only when files of its kind changed:
   `.githooks/tests/mutate.sh`, `scripts/tests/install.mutate.sh`, `cargo mutants --in-diff`, and
   Stryker with `--mutate` on the changed JS files

`scripts/check.sh --no-mutants` skips step 5, for a quick pass while working; it does not
count as done.

GUI changes are also checked in the real session, on Wayland (COSMIC), not under
`GDK_BACKEND=x11`.

## Changelog and releases

Every change a user would notice gets a line under `## Unreleased` in `CHANGELOG.md`, in the
same commit, written for the user, not about the code. A release is made only when the user
asks for it. The version is then set in `Cargo.toml` and on the website, with the binary's size
measured again (`docs/index.html`: the top, the structured data and the figures; `docs/i18n/`).
`## Unreleased` becomes `## X.Y.Z — YYYY-MM-DD`, the commit is `chore(release): X.Y.Z`, and the tag,
annotated, is `vX.Y.Z`. Pushing the tag publishes the release with that section as its text and the
binary it builds, for `install.sh` to download (`.github/workflows/release.yml`, NFR-09).

## Progress

`progress.csv`, at the root of the repository, lists everything done and everything left
to do, one feature per row: `milestone`, `category`, `item`, `requirements` (FR/NFR ids
from `REQUIREMENTS.md`), `status` (`to do`, `doing` or `done`) and `commits` (the short
hashes of every commit that worked on the row, oldest first, joined by ", "). Every row
names at least one requirement that exists in `REQUIREMENTS.md`. `category` is one of:

- `feature`: something the user can now do, a new platform included;
- `bug`: a fix of something that did not work as `REQUIREMENTS.md` says; it goes in the
  milestone of the feature it fixes, and its row starts as `doing`;
- `refactor`: a change in how the code is built, with nothing new for the user;
- `docs`: the README and other documentation;
- `website`: the project website in `docs/`;
- `packaging`: installing Notebook (install scripts, desktop entry, icon);
- `tooling`: the development tools and checks (hooks, scripts, generators, formatters);
- `ci`: the pipeline and the releases.

Always keep it in step with the current state, in the working tree, not only at commit
time:

- `to do` → `doing` as the first step of working on a row, before any code is written,
  so the file shows what is under way at any moment.
- `doing` → `done` only once the work is finished: tested, checked in the real session
  when it is a GUI change, and `scripts/check.sh` passing in full. A row goes back to
  `doing` if a problem found later means it is not finished after all.
- A new requirement or milestone gets its rows, as `to do`, when it is agreed.
- A change that finishes or adds a feature commits its rows with it.
- A commit cannot hold its own hash, so a row worked on in a commit gets that hash in
  `commits` with the next commit, which adds it after any already there.
- Write it with a CSV writer (quote fields that hold commas), in English like the rest of
  the repository.

## Architecture

Layered, in the spirit of clean architecture / DDD: each layer has one job, dependencies
point inwards only, and shared behaviour lives in one place.

```
presentation    window, webview, IPC, the page (JS/CSS)
     |
application     use cases: open, edit, save, tabs, manage notes and folders, settings
     |
domain          pure rules: note and folder names, the tree and its moves, tabs,
                unsaved state, zoom. No I/O, no UI.
     ^
infrastructure  implements the ports: note files, atomic writer, trash, folder
                watcher, settings storage
```

- **Domain** knows nothing about tao, wry, the filesystem or threads. It is plain Rust and the
  most heavily tested layer.
- **Application** orchestrates the domain through traits (ports) such as a note store and a
  settings store.
- **Infrastructure** implements those traits. Nothing in the domain or application layer
  imports it directly; it is wired together in `main.rs`.
- **Presentation** turns user input into application calls and application state into what the
  page shows. JS logic that is not DOM code lives in its own modules so it can be unit-tested.
- **The editor's library lives in the page** and owns the text being edited, the caret and the
  undo history. Everything else follows the layers: files, folders, names, tabs and settings are
  decided in Rust. Keep the library behind one module of ours, so that the rest of the page
  never calls it directly.
- **The library is CodeMirror 6**, chosen by the prototype of milestone M1, which ran in WebKitGTK
  with real key and mouse events. What it showed, to build on:
  - The document is the Markdown text itself, so nothing is lost on saving. CodeMirror turns every
    line ending into `\n` unless `EditorState.lineSeparator` is set to `\n`: with it, a file of
    mixed endings keeps its `\r` in the text; one that is all CRLF is converted and put back.
  - Marks are hidden with replace decorations, worked out only for the visible ranges. Doing it for
    the whole note on every key is slow in a long one.
  - A table is a block widget, and block decorations must come from a state field. The cell being
    edited is a small editor of its own, whose changes go to the note's text, and undo and redo in
    it act on the note. An undo can remove the row being edited: the focus then goes to the note.
  - CodeMirror lays text out in a single column. The columns of FR-37 are one view per column, all
    given the same state and the same transactions, each moved up to where the one before it ends.
    A scroll handler, a mouse selection style and the focus following the caret make them act as
    one. This is our code (`page/dom/columns.js`), and the most delicate part of the editor.
    Heights are only estimates until the library measures, so the layout runs again, a frame at a
    time, until nothing moves. Columns are not scrolled: WebKitGTK may go on painting what one had
    before, and the layer that has it drawn again makes its text heavier. To see the layers, run
    with `WEBKIT_SHOW_COMPOSITING_DEBUG_VISUALS=1`. In a paragraph of more than 20,000 characters
    the library leaves out what is off screen, and a column may be blank.
- **How the editor is built**: `page/lib/look.js` says how a note looks, `lists.js` and `format.js`
  what each key and click changes, `code.js` the keys inside a block of code, `languages.js` the
  languages it is colored in and what each part looks like, `note.js` reads the syntax tree and `keys.js` ties keys to
  changes. They use the library's state and tree, never its view, so `node --test` covers them.
  `page/dom/editor.js` uses the view, with `table.js`, `blocks.js` and `helix.js` beside it, and no other
  module does. The library itself is
  `page/vendor/codemirror.js`; its README has the commands that make it. The library puts its
  styles in a `<style>` element, which the page's policy lets in by a nonce: a test page with a
  looser policy hides what the real window blocks, so check the real binary too.
- **How a table is edited**: the note's selection says which cell is open, and nothing else keeps
  it, so undo, changing tabs and scrolling need no care of their own. `page/lib/table.js` turns the
  table's text into another text for each change, and `page/dom/table.js` draws it and puts a small
  editor in the open cell, which writes to the note at every key. An edit of a table is sent with
  `filter: false`, since the rules that keep a table apart from the text typed beside it would
  take it for that.
- **How a note is kept**: the page has the text, `application/notes.rs` what its file last held, and
  `application/desk.rs` the tabs, saving and closing. `presentation/session.rs` turns each message
  of the page into what the window does. The page tells Rust when a note differs from what is on
  disk; Rust decides everything else.
- **Shortcuts** are in one list, `page/shortcuts.json`, which feeds the page, the tooltips, the help
  and `--help`. Those with `note` work in the editor, which ties them to keys by their id.
- **How the modes of Helix work**: the mode is one for the app, in `page/dom/helix.js`, which takes the
  keys and puts it in the state of each view (`page/lib/mode.js`), since how a note looks depends on
  it. `page/lib/helix.js` has what each key does. In NORMAL the caret is an empty selection drawn
  over the character after it, and a transaction filter keeps it off what is hidden.
  SELECT is NORMAL with a flag, whose motions go through `extendTo`. An accent
  comes from WebKitGTK as a composition, with a preview first: only its end counts as a key.
- **How images work**: the page has `notebook://<name>`, and the file the path. `domain/images.rs` turns
  one into the other, in `OpenNote` as it reads and saves, and in `application/manager.rs` as a note moves.
  The page asks for an image at `/image`, with the note's folder and the address, and Rust says which
  file it is (`protocol.rs`). An image comes in through an `Errand`, which says where it goes and comes
  back with `Reply::Brought`; reading the clipboard, the dialog and the download are in `window.rs`,
  the last with the webview's own HTTPS. WebKitGTK does not tell the page the path of a file that was
  copied: it gives an empty `text/uri-list`.
- **How the help is built**: `page/lib/help.js` says what each subject has and searches it; its
  texts are in the translation files, and a test fails for one missing or left over.
- **Nothing on the page is scrolled by WebKitGTK.** What the user can scroll gets a layer of its own,
  where text is drawn heavier than in the rest of the page (the lesson is csview's). A box that
  scrolls is `overflow: hidden` and goes through `page/dom/scroller.js`, which has the wheel, the
  keys and the bar; never use `overflow: auto` or a lasting `will-change`. Without the desktop's
  font settings the difference does not show: under Xvfb, set `gtk-xft-rgba=rgb` and
  `gtk-xft-hintstyle=hintslight` in the `gtk-3.0/settings.ini` of the test's `XDG_CONFIG_HOME`.
- **How the app comes back as it was**: the page sends `remember` a moment after anything changes,
  and Rust writes it (`application/state.rs`) with the window's size. The place of a note is the
  start of its first line on screen and how far that is scrolled, never a scroll position, since
  heights change with the zoom and the window.
- **How the manager is built**: Rust sends what the notes folder holds as a flat list, and does each
  change asked of it (`application/manager.rs`). The page orders, filters and draws it: names are
  compared by the browser's `Intl.Collator`, which spares a crate for it. `page/lib/tree.js` works
  out the rows and where a drag would go, `search.js` what a search finds, `menu.js` and
  `questions.js` what is offered; `page/dom/manager.js` only places the rows and listens.
  After a change, Rust answers with what was done, then the new list, then the tabs, in that order,
  since each is read with the one before it already known.
- **How exporting and importing work**: `application/transfer.rs` decides what goes, what comes in and
  under which name, one file in memory at a time, through the port `Archive`;
  `infrastructure/zip_archive.rs` is the zip. An import reads the zip three times: to refuse one
  that is not fit, before anything changes; to find the conflicts; and to bring the files in. The
  zip has a format version of its own, to raise only when an older Notebook would import it wrongly.
  The system's file dialog is GTK's native one, opened by `window.rs`.
- **How the sync is built** (M17): `application/cloud.rs` runs on a thread of its own, takes `Order`s
  and answers with `News`, which `session.rs` turns into what the page is told. HTTPS is libsoup's, which
  WebKitGTK already uses; the keyring is the Secret Service, spoken to through gio. What is secret goes in
  a `Secret`, which `{:?}` does not show. `domain/sync.rs` compares the two sides with what both had
  the last time, the `Ledger`, and says the steps; `application/syncing.rs` does them, each checked
  right before; `drive.rs` is what is asked of Google. `test_drive.rs` is a Drive in memory, and a test
  there does things at random on two computers, one syncing in the middle of the other too: after a
  change, run it once with many more seeds. Drive lets files share a path, so `placed` gives each one its
  own and says the `Fix`es that make Drive so, the same on every computer. The
  binary has the sync only when built with `NOTEBOOK_GOOGLE_CLIENT_ID` and
  `NOTEBOOK_GOOGLE_CLIENT_SECRET` in the environment. The tests of the keyring have a bus of their own
  that starts no service: with `dbus-daemon --session`, asking for a keyring starts the user's.
  A note in a tab is left out of what a sync does, and `Synced::waiting` names those that changed in
  Drive. Each `OpenNote` keeps that in `Elsewhere`: `Changed` freezes it on the page
  (`page/lib/frozen.js`), and `Coming`, once the user asks for it, lets the sync treat it as one in no
  tab. Until it comes, saving is refused and the watcher leaves it alone.
  What is known of a note by its path, such as that it is private, goes on with it through `Shift`,
  which a sync tells before a note is somewhere and after it is no more. Which notes are private is
  compared with the `Ledger` too, and an `Order::Sync` says how many `Shift`s it had `seen`, so that one
  given before a lock came does not undo it.
- **How the website is built**: `docs/` is csview's site adapted. `docs/lib/page.test.js` holds it to the
  app: version, shortcuts, palettes, fonts, translations. The note that writes itself is in the
  HTML whole; `docs/lib/writing.js` says what shows at each key and `docs/dom/demo.js` draws it. After
  a change to that window, run `scripts/og-image.sh`.
- **Tests of the trash** (`tests/trash.rs`) run themselves again as a child process with another
  `HOME`, so that they never reach the user's trash.
- The module layout above is the target. Before adding a module, crate or folder that does not
  fit it, ask.

## Reuse before you write

- **Search first.** Before writing a function, search this codebase for one that already does
  it, or does most of it, and extend that. Two functions that do the same thing is a bug.
- **Then look at [csview](https://github.com/marcos-venicius/csview).** It already solves, in the same stack: the layers, the
  window and webview setup, the custom protocol for embedded assets, tabs with state kept per
  tab, the Sereno themes, translations, settings, the shortcut table that feeds `--help` and
  the help panel, manual saving with an atomic writer, changes on disk, the app's own menus
  and dropdowns, the hooks, `scripts/check.sh` and `install.sh`.
- **Then [mark](https://github.com/marcos-venicius/mark)**, for how it renders Markdown.
- Copy and adapt; do not depend on either crate. Tell the user what you took from where.
- **Then use a well-known crate** for a solved problem (Markdown parsing, file watching)
  instead of hand-rolling it, subject to the dependency rule above.

## Language of the UI

The UI ships in pt-BR and en-US. Every user-visible string comes from the translation
files, one per language, keyed by the same identifiers; no string is hard-coded in Rust
or JS. A new string is added to both files in the same change.
