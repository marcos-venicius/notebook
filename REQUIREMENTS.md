# Notebook — Requirements

A minimalist desktop app for taking notes: a page to write on, tabs, and folders managed
inside the app. Notes are written with Markdown syntax and are always shown formatted, with
no switch between an editor and a preview. Linux only for now.

The application is called **Notebook** and the binary **`notebook`**. It belongs to the same
family as `mark` and `csview`.

What is agreed but not built yet is in sections 14 and 15. What is still to be decided is in
section 15.

---

## 1. Scope

- **MVP**: the enriched text editor, tabs, the note manager, zoom, settings, saving and
  installing. It has **no modes** unless asked for (section 11): it is used with the mouse and the usual shortcuts of any
  editor. The only Helix-like keys are `j` and `k` in the note manager (FR-53) and `Ctrl+D` and
  `Ctrl+U` in the note (FR-57).
- **After the MVP**: a short list of Helix motions, off until turned on (section 11).

## 2. Stack and platform

- **NFR-01** A single Rust binary using **tao + wry**, the same base as `mark` and `csview`.
  No bundled browser and no frontend build step: CSS, JS and fonts are compiled into the
  binary.
- **NFR-02** The architecture follows `csview`'s layers (domain, application, infrastructure,
  presentation), as `CLAUDE.md` describes.
- **NFR-03** Target platform: Linux, tested on Wayland (COSMIC).
- **NFR-04** Distribution: `install.sh`, one line to paste in a terminal, which downloads the latest
  release (NFR-09), checks it against its checksum and installs the binary, the `.desktop` file and
  the icon under `~/.local` (or `PREFIX`). It needs no clone and no Rust, and running it again
  updates Notebook. When the system lacks a library, it says which and what to install.
  - In a clone, `./install.sh --build` builds the binary from the source instead. It is the way for
    who is not on x86_64, the only processor with a binary.
  - Something wrong with the download installs nothing.
  - `uninstall.sh`, one line too, removes what was installed and leaves the notes and the settings alone.

  The icon, a closed notebook
  with a page marker, follows the family's rules: flat, one `<rect>` in `#1f6feb` and one white
  `<path>`. It is `assets/notebook.svg`, and `scripts/icon.sh` draws its PNG.
- **NFR-05** Every new dependency needs an explicit reason.
- **NFR-06** Nothing of the user leaves the machine: no telemetry, and no network request but for the
  images of the internet that a note has (FR-83, FR-87) and, once the user connects a Google account,
  those to it (FR-77). The page's Content Security Policy allows
  only those images, the app's own assets, and the styles the editor's library makes,
  under a nonce that is new every time the app opens.
- **NFR-07** The same checks as `csview`: a `commit-msg` hook, strict formatters and linters at
  pinned versions, `scripts/check.sh`, and mutation testing scoped to what changed.
- **NFR-08** The editor is **built on CodeMirror 6** (MIT), not written from scratch. Its bundle is
  built once, pinned to a version and kept in the repository with its license and the commands
  that made it, as `mark` does with mermaid, so building Notebook needs no npm. It runs under
  NFR-06: no `eval`, and no request of its own.
- **NFR-09** **Releases.** Versions follow Semantic Versioning, written in `Cargo.toml` and on the
  website. A release renames `## Unreleased` in `CHANGELOG.md` to `## X.Y.Z — YYYY-MM-DD` and is
  tagged `vX.Y.Z`. Pushing the tag publishes it on GitHub, marked as the latest, with that section as
  its text. A tag that is not the version in `Cargo.toml`, or that has no section, publishes nothing.
  - It has a package for Linux on x86_64, with its checksum, and `install.sh` and `uninstall.sh`. The
    package has the binary, the `.desktop` file, the icon and the licenses.
  - The binary is built by the workflow in Ubuntu 22.04, so that it runs there and in anything newer.
  - It has the sync (NFR-10). Without the credentials for that, the workflow fails and publishes nothing.

## 3. The editor

- **FR-01** The note is **always shown formatted and always editable**. There is no source
  view and no preview mode.
- **FR-02** Supported blocks: paragraphs, headings, bulleted lists, numbered lists, task lists,
  tables, quotes, dividers and code. Supported inline formats: bold, italic, underline, code and
  links.
- **FR-03** Typing Markdown formats as it is typed: `# ` to `###### ` for headings, `- ` for a
  bullet, `1. ` for a numbered item, `[ ] ` for a task, `> ` for a quote, `---` for a divider,
  `**bold**`, `*italic*`, `` `code` `` and `[text](address)`. `---` right under a paragraph is a divider too: a
  blank line goes between them, since Markdown would make the paragraph a heading.
- **FR-04** The Markdown marks are hidden, except those of the element the caret is in, which
  show dimmed so that they can be edited. A heading's `#` marks show in the left margin, so
  the heading does not move when they appear. A list's marks always show as its bullet, number or
  checkbox, and the caret never stops before a bullet or a checkbox.
- **FR-05** **Underline** has no Markdown syntax. `Alt+U` applies it, since `Ctrl+U` moves
  through the note (FR-57), and it is written in the file as `<u>text</u>`.
- **FR-06** `Ctrl+B`, `Ctrl+I`, `Alt+U`, `Ctrl+E` and `Ctrl+K` apply or remove bold, italic,
  underline, inline code and a link on the selection. With no selection, they put the marks around the caret, or take
  off the format it is in. Over several lines, each line gets its own marks. A new link leaves
  the caret in its address.
- **FR-61** **Inline code** is set in the font of code, on a background of its own. Nothing is
  formatted inside it: another format goes around the whole of it, and code put on text that has
  other formats takes them off. Code that has backticks in it gets more of them as its mark. It
  works in a table's cell too.
- **FR-62** **Blocks of code**, in a box of their own.
  - Typing ` ``` ` in an empty line opens a block, closed below; the language may follow, and
    `Enter` goes to the code. The menu of blocks (FR-13) has it too.
  - The fences, the lines of backticks, show dimmed with the caret in the block. Away from it only
    the name of the language shows, in the box's corner. The text does not move between the two.
  - The code is colored in shell, JSON, JavaScript, TypeScript, HTML, CSS, Python, Rust, Go, SQL,
    YAML, TOML, C and C++, with the colors `mark` has. In any other language it has none.
  - Everything typed inside is text: no mark formats, `/` opens no menu and the shortcuts of the
    formats do nothing. Long lines wrap.
  - `Enter` keeps the indentation of the line. `Tab` and `Shift+Tab` indent and outdent the lines
    selected by two spaces.
  - `↓` in the last line leaves the block, and makes a line under it when the note ends there.
    Typing the closing ` ``` ` again leaves it too.
  - `Backspace` and `Delete` never join a line of text with a fence. They take a block with no code
    away whole. `Backspace` right after the opening ` ``` ` turns the code back into text.
  - Code indented by four spaces, with no fences, shows in the same box, with no colors.
- **FR-07** Clicking a task's checkbox checks or unchecks it. A checked task shows dimmed.
- **FR-69** `Ctrl+Enter` checks or unchecks the task the caret is in, in any mode. In NORMAL (FR-46),
  `Enter` does it too. While writing, `Enter` still starts the next item (FR-09).
- **FR-08** `Ctrl+click` on a link opens it: a web address in the browser, another note in a
  tab. A plain click places the caret. Only `http`, `https` and `mailto` addresses leave
  Notebook. Of the rest, only a path to a `.md` file inside the notes folder opens, read from the
  folder of the note the link is in, with any `#part` at its end left out; any other opens nothing.
- **FR-09** `Enter` in a list starts the next item, and in an empty item leaves the list. `Tab`
  and `Shift+Tab` indent and outdent an item, with everything inside it, and do nothing outside a
  list. `Enter` in an empty item inside another goes out one level. Numbered lists renumber
  themselves when an edit adds, removes or moves an item, from the number they start at. `Enter`
  in an empty line of a quote leaves the quote.
- **FR-10** **Undo and redo** (`Ctrl+Z`, `Ctrl+Shift+Z` or `Ctrl+Y`) per tab, for the whole
  session, covering every edit of the note's content.
- **FR-11** **Find** in the note. `Ctrl+F` opens a search bar at the top right of the page, which
  looks for text in the note, ignoring case and accents. Every match is marked as it is typed, and
  the bar shows which one is current and how many there are. `Enter` and `Shift+Enter` go to the
  next and the previous match, going round at the ends; `Esc` closes the bar and leaves the current
  match selected. In NORMAL, `/` opens it too (FR-47).
  - Typing goes to the first match from where the caret was, and back there when there is none.
  - It opens with the text selected in the note, when that is in one line, or else with what was
    looked for last. `Ctrl+F` in the open bar selects its text.
  - It looks for the text as the file has it, marks included. In a table, a match is in one cell.
  - The bar stays open when the tab changes, and looks in the note shown.
- **FR-57** `Ctrl+D` and `Ctrl+U` move half a screen down and up, as in Helix: the page scrolls and
  the caret goes with it. With a selection, it is dropped.
- **FR-63** The page follows the caret: a key that moves it, or types, scrolls as far as it takes to
  show it, also in a table's cell. On the first line, the page goes all the way up.
- **FR-12** **Nothing in a file is lost.** Markdown that Notebook does not support (raw HTML,
  formulas and so on) is shown as plain text and is written back unchanged. Opening a
  note and saving it with no edits leaves the file identical, byte for byte.
  A file that is not UTF-8 text is not opened, since showing and saving it could lose some of it.
- **FR-83** **Images show in the note.** `![text](address)` shows the image: PNG, JPEG, GIF, WebP and SVG.
  - It has its own size, up to the width of the text, and follows the zoom.
  - With the caret in it, its Markdown shows too, dimmed, as any other mark (FR-04).
  - One that is not found, or cannot be read, shows as a box with its text and its address.
  - The preview of "Open a note" (FR-25) shows images too. Those of a private note that is hidden are
    hidden with it (FR-70). In a table's cell an image stays as text.
  - An image of the internet (`http`, `https`) shows like any other, with no need to bring it in: it is
    asked of its site when the note shows, without saying where from. Offline, it is a box. While a
    private note is hidden, its images are not asked for.
- **FR-86** **Putting an image in a note.** Each way copies the image to `.images` and writes it where the
  caret is, or where it was dropped, as one change to undo:
  - pasting an image, such as a screenshot. When what was copied has text too, the text is pasted;
  - pasting image files copied in the system's file manager;
  - dropping image files on the note;
  - "Image" in the menu of blocks (FR-13), which opens the system's file dialog. Canceled, what was typed
    after the `/` stays, selected.

  It works in a note not saved yet. When the image cannot be copied, the bar over the note says why
  and the note does not change. Several images come in together, one beside the other, or none does.
  Dropped on a table, they go under it.

  While files are dragged over the note, a mark follows the pointer and shows where they would go: a
  line between the letters, or one under the table. Where they cannot be dropped, there is none.
- **FR-87** **Bringing an image in**, for who wants it with the notes. An image from anywhere else, such
  as another folder or the internet, shows where it is, and nothing asks for it to be moved. With the
  pointer over it, or the caret in it, a floating button, "Bring to Notebook", copies it to `.images`
  and changes its address to `notebook://`. The change can be undone, and the first image stays where
  it was.
  - For an image of the internet, that is an extra: it downloads it, so that it shows offline too, and
    goes on showing if its site takes it away.
- **FR-89** **Seeing an image large.** A click on an image of the note shows it over the whole window, on a
  dark backdrop, whole and at its own size at most.
  - The wheel zooms it, up to 20 times, keeping what is under the pointer there, and dragging moves it.
  - `Esc`, the × and a click outside the image close it, and so does its private note hiding (FR-70).
  - The click leaves the caret where it was: its Markdown is reached by the arrows or a click beside
    it. In the preview of FR-25 a click does nothing, and `Ctrl+click` opens a link as always (FR-08).

## 4. Inserting blocks with `/`

- **FR-13** Typing `/` at the start of an empty paragraph opens a menu of blocks: heading,
  list, numbered list, task list, table, quote, divider, code block, link and image (FR-86).
  Each entry shows the Markdown that does the same. Any empty line of the note will do, but not one inside a quote, a
  list or code, where a `/` is only a `/`.
- **FR-14** Typing narrows the list, `↑` and `↓` move, `Enter` or a click inserts and `Esc`
  closes, leaving the text typed. Names work in both languages whatever the interface's:
  `/table` and `/tabela` are the same. A block is found by the start of any word of its name. While
  nothing matches, the menu is out of sight and the keys are the note's.

## 5. Tables

- **FR-15** `/table` inserts a table with a header, one row and two columns, all empty, and places
  the caret in its first cell.
  - A cell holds text with the inline formats of FR-02, whose marks show as in FR-04, and the keys
    of FR-06 work in it. A long text wraps, and a table is never wider than the page.
  - Typing the Markdown of a table makes one too: it shows formatted once the caret leaves it, or
    with `Enter` at its end, which starts a new row. A pasted one shows when the caret leaves it.
  - A table inside a quote or a list shows as the text it is.
- **FR-16** `Tab` and `Shift+Tab` go to the next and previous cell and select its text. `Tab` in
  the last cell adds a row.
  - `Enter` goes to the cell below and, in the last row, leaves the table; so does `Esc` from any
    cell. The arrows go from cell to cell at the ends of the text, and into and out of the table.
  - Leaving a table that ends the note, or going up from one that starts it, makes an empty line
    there.
  - `Ctrl+A` selects the cell's text and, pressed again, the note. A selection with the mouse stays
    in one cell; one that starts outside takes whole tables.
  - `Backspace` at the start of the text after a table, and `Delete` at the end of the text before
    it, go to the table and erase nothing. Text typed right under a table stays out of it: an
    empty line goes between the two.
- **FR-17** With the pointer over a table, or the caret in it, a `+` on its right edge adds a
  column and one below it adds a row, at the end of the table.
- **FR-18** A right click on a cell offers: row above, row below, column to the left, column to
  the right, align column, delete row and delete column. `Shift+F10` or the menu key opens the same
  menu from the keyboard.
  - "Align column" then offers left, center and right, with the current one marked.
  - The first row is always the header: with it deleted, or with a row added above it, the row now
    first is the header. Deleting the only row or the only column deletes the table.
- **FR-19** Tables are written in the file as Markdown pipe tables. An edit changes only the cells
  it is about: the spacing of the others stays as it was. A `|` typed in a cell is written `\|`.
  - A row of the file with more cells than the header shows them all, and one with fewer shows
    empty ones, which are written once the caret goes into them.

## 6. Notes and folders

- **FR-20** Every note is a **`.md` file in an ordinary folder**, and every folder inside it is
  a folder in the app. The files open in `mark`, in Helix or anywhere else.
- **FR-21** The first run asks where to keep the notes, proposing `~/Notas` in pt-BR and
  `~/Notes` in en-US, and creates the folder when it does not exist. The settings can change
  it later.
  - The folder is written whole, from `/` or `~`. When it cannot be used, or the choice cannot be
    kept, the screen says why and asks again.
  - When the folder chosen before is not there at the start, it asks again, proposing that one.
- **FR-22** The **note manager** is a panel on the left, opened and closed with `Ctrl+Shift+E`
  or the button at the start of the tab strip. It shows folders and notes, without the `.md`,
  so the system's file explorer is never needed.
  - Hidden files and folders, and files that are not `.md`, do not show. A link to a folder shows as
    a folder, unless it leads back to one it is in.
- **FR-68** In the note manager, a note has a file icon before its name. Folders keep their arrow.
- **FR-23** Folders come first, then notes, each by name; there is no manual order. A click on a
  note opens it, a click on a folder opens or closes it. A right click opens a menu, and its
  actions also work from the keyboard on the selected entry:
  - on a note: Open (`Enter`), Rename (`F2`), Delete… (`Delete`);
  - on a folder: New note here, New folder here, Rename (`F2`), Delete… (`Delete`);
  - on the empty area: New note and New folder, at the root.
  - A new note, a new folder and a rename are typed in place, in the tree: `Enter` confirms and
    `Esc`, or a click elsewhere, cancels. A new note opens, empty, as soon as it is named.
  - A name may be typed with or without the `.md`. One that is empty, starts with a dot, has a `/`,
    or, for something new, is taken, is refused with the reason under the field.
  - The two buttons at the top of the panel make a new note and a new folder at the root.
- **FR-53** **Keyboard in the manager.** While it has the focus, `j` or `↓` goes down, `k` or `↑`
  goes up, and `Enter` opens the selected note, or opens or closes the selected folder. While a
  name is being typed, `j` and `k` are letters like any other. `Ctrl+Shift+E` opens the manager
  with the focus in it, on the note on screen. `Shift+F10` or the menu key opens the menu of the
  selected entry, and `Esc` goes back to the note.
- **FR-71** While the manager has the focus, `a` makes a new note, `d` a new folder, `r` renames the
  selected entry and `D` deletes it, with the confirmation of FR-24. What is new goes in the selected
  folder, in the folder of the selected note, or at the root when nothing is selected. `F2` and
  `Delete` go on working, and these letters are plain letters in the search field and in a name being
  typed. They do not depend on the modes of Helix.
- **FR-72** `Alt+E` takes the focus to the manager, on the note on screen, opening the panel if it is
  closed. It never closes it: pressed there, it goes back to the note, as `Esc` does. `Ctrl+Shift+E`
  goes on opening and closing the panel.
- **FR-54** **Search in the manager.** A field at the top of the panel finds notes and folders by
  name, ignoring case and accents, as it is typed:
  - the tree keeps only what matches, with the folders that lead to it open and dimmed, and the
    matching letters marked;
  - `↓` or `Enter` goes to the first result, where the keys of FR-53 work. `Esc` clears the
    search and brings the tree back as it was;
  - `/` puts the caret in the field while the manager has the focus.
- **FR-50** **Notes and folders move by drag and drop, animated**. It is the only way to move them:
  there is no "Move to" command:
  - the entry lifts off the tree and follows the pointer, leaving its place open;
  - the folder it would go to is highlighted as a whole, its contents included. Over a note,
    that is the note's folder; over the empty area, the root;
  - a closed folder opens when the pointer rests on it for 0.6 s;
  - near the top or the bottom of the panel, the tree scrolls;
  - on drop, the entry slides into its place in the alphabetical order and the others make room
    for it (0.2 s). `Esc`, or dropping it where it came from, slides it back;
  - a folder cannot go into itself: its contents dim while it is dragged;
  - with reduced motion asked for in the system, nothing slides.
- **FR-51** Moving or renaming a note that is open keeps its tab, with its unsaved changes and its
  undo history.
- **FR-52** When moving or renaming meets an entry that already has that name, nothing changes and
  a dialog over the window says so:
  - for a note, it offers Cancel and **Replace**. Replacing sends the note that was there to the
    system's trash. If that note was open, its tab closes, or stays as a new note when it had
    unsaved changes.
  - for a folder, it only informs, with an OK button: folders are never replaced or merged.
- **FR-24** Deleting asks for confirmation and sends the file to the system's trash.
  Deleting a folder says how many notes go with it, and when it also holds files that the manager
  does not show. The tab of a deleted note closes, unless it has unsaved changes: it then stays, as
  when the file is gone (FR-34).
- **FR-25** `Ctrl+Space` opens a note by name, ignoring case and accents. The list of matches is on
  the left and, on the right, a **preview** of the highlighted note, formatted as in the editor.
  - The caret stays in the search field. `↓` and `↑` move through the list, and the preview
    follows; the first match starts highlighted.
  - `Enter` or a click opens the highlighted note in a tab (FR-28), and `Esc` closes the list.
  - Names that start with what was typed come first, then those with a word that does, then the
    rest, each group by name. With nothing typed, every note is listed. At most 200 are drawn.
  - The preview of an open note shows it as it is in its tab, unsaved changes included.
- **FR-26** Changes made to the folder outside the app show in the manager by themselves.
- **FR-84** **The folder of images.** Images that come into Notebook are copied to `.images`, in the notes
  folder. It is hidden, so the manager does not show it.
  - Each is named after when it was put there, in UTC, and what is in it: `20261228T143205Z-3fa94c1b.png`
    came in on December 28, 2026, at 14:32:05. By name, they are in the order they came in, and two
    computers never give one name to two images. The code is the start of the SHA-256 of the file.
  - An image that is already there is not copied again: the one there is used, with its first date.
  - Nothing is deleted from it by itself, not even when no note has the image any more: another note,
    or undo, may still need it. FR-88 is how the user cleans it.
  - An export takes it, though it leaves other hidden folders out (FR-75), and an import brings it in
    (FR-76).
- **FR-85** **`notebook://`.** In Notebook, the address of an image of that folder is `notebook://` and its
  name, such as `notebook://20261228T143205Z-3fa94c1b.png`, in any note. It is how the address is shown
  and typed, and is never what the file has: the file gets the path from the note to the image, such
  as `../.images/20261228T143205Z-3fa94c1b.png`, so that other programs show the image
  too (FR-20). The user never sees one become the other.
  - The path is always relative to the note, never absolute, so that it works on another computer,
    wherever its notes folder is.
  - Reading a note turns the path into `notebook://`, and saving turns it back. Only the address of an
    image is changed, never what is in a block of code or in the text.
  - A note opened and saved with no edits is still the same, byte for byte (FR-12).
  - Moving a note, or a folder, in Notebook writes the paths again in the files that need it. A note
    with unsaved changes keeps them unsaved.
  - After another program moves a note, its images are still found by their name in `.images`, and the
    paths are put right the next time the note is saved.
- **FR-88** **Cleaning unused images.** "Clean up unused images…" in the settings finds the images of
  `.images` that no note has, such as those of notes deleted since.
  - It says how many there are and how much space they take, and asks before doing anything. With
    none, it says so.
  - They go to the system's trash, as notes do (FR-24), so a note brought back from it can have its
    images back too.
  - An image is in use when its name is anywhere in a note of the notes folder, or in a tab, unsaved
    changes included. When a note cannot be read, nothing is cleaned, and a dialog says which.
  - Only images named as FR-84 says are cleaned: any other file in `.images` stays.

## 7. Tabs

They work as in `csview`:

- **FR-27** Each open note is a tab, and a tab shows one note: the MVP has no split view. `Ctrl+T`
  or the `+` opens an empty tab, which is a new note, as `Ctrl+N` does (FR-32); `Ctrl+W`, the `×`
  or the middle button closes one; `Ctrl+Tab` and `Ctrl+Shift+Tab` go through them, round at
  either end. Dragging reorders them. Closing the last tab leaves a new note in its place.
  - A right click on a tab opens a menu: "Close", "Close other tabs", "Close tabs to the right",
    "Close tabs to the left", "Close all tabs" and, apart, whether its note is private (FR-70). What
    would do nothing there is greyed.
  - Closing several asks once about those with unsaved changes (FR-55), and Cancel closes none. When
    the tab on screen closes with them, the one that was clicked is shown.
- **FR-28** **A note is never open in two tabs.** Opening one that already has a tab focuses that
  tab, as it was left, and opens no other. This holds wherever it is opened from: the manager,
  "Open a note" or a link in another note. A symbolic link and the file it leads to are the same
  note. A note opened from a tab that holds a new, empty note takes that tab's place.
- **FR-73** Every tab shows its borders, so that its name and its × are seen to belong together. The
  current one still stands out, joined to the note under it.
- **FR-70** **Private notes.** A note can be private, so that it is not shown by accident. This is no
  encryption and protects no data: the file is not changed, and any other program reads it. Whether a
  note is private and whether it shows now are two things, each with its own control.
  - **Private or not.** "Make private" and "Stop being private" are in the menu of a note in the
    manager (FR-23) and in the one that a right click on its tab opens. The lock button in the tab
    strip does the same to the note on screen: it shows an open lock or, when the note is private, a
    shut one, in color, and is always enabled. Only a note saved in the notes folder can be private:
    for any other, the button says so. Making private a note that is open hides it at once.
  - A note that is hidden, or in no tab, does not stop being private, since that would show it: the
    button and the menus say that it has to be shown first.
  - **Showing or hiding.** A private note is hidden when it is opened, and when Notebook starts. Its
    tab has a lock, a text saying that it is private and a "Show" button. Holding `Alt+L` for a
    second, or the button, with the mouse or with `Enter` or `Space`, fills a bar and shows the note.
    Letting go before the end empties the bar and changes nothing. What is held after the end does
    nothing, and types nothing in the note.
  - `Alt+L` hides at once the private note on screen, if it shows. It is always about the note on
    screen, also with the focus in the manager, and does nothing to a note that is not private.
  - A private note hides by itself after 5 minutes with nothing done in it: no key, click or wheel.
    Each tab counts its own time, also while another is on screen, and coming back to it starts the
    count again. The time the computer is asleep counts. Hiding a note keeps its unsaved changes and
    its undo history. While it is hidden, its words are not counted and it is not searched.
  - A private note has a lock beside its name in its tab, in "Open a note" and, in place of the file
    icon, in the manager. In "Open a note", it has a lock and a text saying that it is private instead
    of the preview, even when it is showing in a tab.
  - Which notes are private is kept with what Notebook remembers between runs (FR-56). The lock
    follows a note renamed or moved in Notebook, alone or with its folder, goes when the note is
    deleted or replaced, and is lost when another program renames or moves it, unless the notes are synced (FR-82).
- **FR-29** Each tab keeps its own state: undo history, caret, scroll position and zoom.

## 8. Saving

- **FR-30** Saving is **manual**, with `Ctrl+S`. There is no auto-save.
- **FR-31** A note with unsaved changes shows `●` in its tab, in place of the `×`, which comes back
  under the pointer, and beside its name in the note
  manager. Both go away when it is saved, or when undo brings it back to what is on disk.
  A closed folder with such a note inside, at any depth, shows an outlined dot, `○`; opened, it
  gives way to the dots of what is in it.
- **FR-55** Closing a tab, or the app, with unsaved changes asks first, as in `csview`:
  - with one note, "Save the changes?" names it and offers Cancel, Don't save and Save;
  - with several, it lists them and offers Cancel, Discard all and Save all;
  - Cancel and `Esc` close nothing. If a save fails, nothing closes, the note stays pending and its
    tab is shown;
  - saving a new note from here names it as `Ctrl+S` does (FR-32).
- **FR-74** `Ctrl+Q` closes Notebook as the window's close button does, with the question of FR-55
  when there are unsaved changes. Like that button, it works with a dialog open and on the first
  run: any other dialog closes before the question shows.
- **FR-32** `Ctrl+N` opens a new note. Its first `Ctrl+S` asks nothing: it saves the note at the
  root of the notes folder as "Untitled" ("Sem título" in pt-BR), then "Untitled 2",
  "Untitled 3" and so on, taking the lowest number free. The name of a note that is open counts as
  taken, even with its file gone. The user renames or moves it from the
  manager when they want to.
- **FR-33** Saving writes to a temporary file and swaps it in atomically. If it fails, the file
  on disk stays intact, the changes stay pending and a bar over the note says why.
  The file keeps its permissions. When the note is a symbolic link, the file it leads to is the
  one saved and the link stays.
- **FR-34** If an open note changes on disk, a bar offers to reload it. With unsaved changes, it
  asks whether to reload and lose them or to keep them.
  - The note is not saved over the change until the bar is answered. Once the user keeps their note,
    or closes the bar, saving writes over what is on disk, and the note counts as unsaved until
    then (FR-31).
  - Undo brings back what the note had before reloading. What is on disk is not loaded when it is
    not UTF-8 text.
  - If the file is gone, the bar says so, the note counts as unsaved and saving writes it again.
  - A change to the file that a symbolic link leads to is noticed when the window gets the focus.
  - Each change is told once. A file written again with the same bytes has not changed.

## 9. Zoom

- **FR-35** Zoom with `Ctrl++`, `Ctrl+-`, `Ctrl+0` (100%) and `Ctrl` + mouse wheel, **with no
  fixed limit in either direction**. Each step is 10% over the one before it. Each tab has its own
  zoom, and the first line on screen stays there as it changes. The text grows or shrinks to the new
  size in a sixth of a second; in several columns (FR-37), where it moves too far for that, the
  columns fade in instead. With the system set to less motion, it changes at once.
- **FR-36** The text reflows to the window's width: zooming in never causes sideways scrolling.
- **FR-37** Zoomed far enough out for more than one column to fit, the note flows into columns
  side by side, so a whole note can be seen at once. There are columns only under 100%.
  - They are one note: the caret, a selection with the mouse and typing go from one to the next.
  - A cut between columns never goes through a line of text or a row of a table.
  - When the note ends before the last column that fits, those it has are centered.
  - The wheel goes on, or back, one column at a time, and the page follows the caret.
- **FR-60** **Full width.** Text is set in a column narrow enough to read well, with the room left
  at its sides. A button beside help, or `Alt+W`, has it take the whole width of the window
  instead, and back. It holds for every note, and for the next time the app opens. In full width
  there is one column at any zoom. The first line on screen stays there.

## 10. Interface

- **FR-38** The window holds only the tab strip, the page and a status line. There is no
  toolbar. The tab strip has the manager's button on its left and, on its right, lock
  (FR-70), full width, help and settings, in that order. Each button's tooltip shows its shortcut.
- **FR-39** The status line shows the note's folder and name, and its word count. The zoom takes
  the count's place while it is not 100%. The folder is shown from the notes folder, and whole for
  a note outside it. With the keys of Helix, the mode comes first (FR-46). Marks, tags and addresses of links are not counted as words.
- **FR-40** Notes are set in **Literata**, the interface in Inter and shortcuts in JetBrains
  Mono. All of them are embedded in the binary. Text looks the same whether or not what it is in
  scrolls. The bar of what scrolls shows while the pointer is over it.
- **FR-41** Two themes, **Sereno Light** and **Sereno Dark**, with the same palettes as `csview`.
  The setting also offers "System", which follows the desktop's light or dark preference and
  is the default.
- **FR-42** The interface is in en-US or pt-BR. The setting also offers "System", which follows the
  system's language, uses en-US when that is neither, and is the default. All its text comes from
  one translation file per language.
- **FR-43** Settings (`Ctrl+,`): language, theme, the keys of Helix (FR-46), which are off by
  default, notes folder, export (FR-75), import (FR-76) and cleaning
  unused images (FR-88). Changes apply at once.
  The folder is typed, as in the first run (FR-21), and is created when it does not exist. Changing
  it moves nothing, and the notes already open keep their tabs. At the bottom is the version of
  Notebook.
- **FR-44** **Help.** `F1`, or the help button beside the settings, opens a dialog in the format of
  `csview`'s, which explains the whole app and not only its shortcuts:
  - on the left, a search field and the subjects, each with its number of entries: Writing, Blocks
    and tables, Images, Notes and folders, Tabs, Saving, Google Drive, Find and move around, Zoom and width, Helix
    keys, Settings and files;
  - on the right, the subject picked: a sentence that introduces it, then its entries. An entry
    says what can be done, with a detail under it when it needs one, and how: the keys, the
    Markdown to type or the mouse gesture, each with its own look. Behavior that has no key, such
    as what happens to unsaved changes, is an entry too;
  - the search starts focused. It covers the text and the keys of every subject, ignoring case,
    accents and spaces, marks what matched and groups the results by subject. Picking a subject
    clears it;
  - it describes only what the installed version does: one with no sync (FR-77) does not tell of it. A change that adds or alters something the
    user can do updates the help in the same change, in both languages;
  - shortcuts come from a single list in the code, which also feeds `--help` and the tooltips.
- **FR-45** Settings are kept in `~/.config/notebook/config.toml`, and the state of FR-56 in
  `~/.local/state/notebook/`, following `XDG_CONFIG_HOME` and `XDG_STATE_HOME`.
- **FR-56** **The app opens as it was closed.** It brings back:
  - the tabs, in their order, and the one that was shown;
  - each tab's scroll position, caret and zoom;
  - whether notes are in full width (FR-60);
  - the note manager: open or closed, which folders were open, its scroll and its selection;
  - the window's size, and whether it is maximized.

  A note deleted or moved outside the app since then just does not come back, nor does a new note
  that was never saved. The undo history and
  the changes discarded on closing (FR-55) are not kept. The state is written as it changes, not
  only on closing, so it survives a crash too.
- **FR-58** **One window.** Running `notebook`, or opening it from the launcher, while it is already
  open brings its window to the front and opens no other.
- **FR-59** **Command line.** `notebook` opens the window and gives the terminal back at once:
  the window stays open when the terminal closes. `--foreground` (`-f`) keeps it attached until
  the window closes. An error in the arguments is said before that. `notebook --help` (`-h`)
  shows the options and the shortcuts, and `notebook --version` (`-V`) the version, in the
  language of the interface. Any other argument is an error.

- **FR-75** **Export.** "Export…" in the settings writes one zip file, where the system's file dialog
  says, to be imported in another machine.
  - It has the notes folder as it is on disk: notes, folders, empty ones too, and any other file,
    such as images. Hidden files and folders stay out, but for that of images (FR-84), as
    does what has a name that is not text, and the zip itself when it is written there. What a link leads to goes in its place.
  - It has the theme, the language, which may be "System", the keys of Helix, full width and which
    notes are locked. The place of the notes folder, the tabs and the window's size stay out, since
    they are of each machine. Locked notes go as they are: the lock is no encryption (FR-70).
  - With unsaved changes, it asks first, listing the notes: Cancel, Export without them, which takes
    what is on disk, or Save and export.
  - The zip is written whole or not at all: when something cannot be read or written, a dialog says
    why and a file that was there stays as it was.
  - Inside, `notebook.toml` has the settings and the version of the format, and `notes/` the folder.
- **FR-76** **Import.** "Import…" in the settings, and on the first run, brings in what FR-75 wrote. On
  the first run, the notes go to the folder written in the field, which is then the notes folder.
  - What the zip has joins what is in the notes folder: folders of the same name become one, and
    nothing that is only here is touched. A file that is the same here is left alone.
  - For each file that is here with something else in it, a dialog asks what to do: **Replace**,
    which sends the one here to the system's trash, **Keep both**, which brings the other in under
    the first name free ("Ideas 2"), or **Keep the current one**. "Keep both" starts chosen, and
    with several files one choice can be given to all. Cancel imports nothing.
  - A folder is never replaced: when one side has a folder and the other a file of the same name,
    what comes in gets the first name free.
  - The settings of the zip take the place of the current ones. A note that comes in, or is the same
    here, is locked if it was; importing never unlocks a note that stays here.
  - An open note that is replaced shows what came in or, with unsaved changes, the bar of FR-34.
  - A file that is not an export of Notebook, or is of a newer version of the format, is refused
    with nothing changed. When the disk refuses something midway, a dialog says why; what already
    came in stays, and importing again goes on from there.

### Shortcuts

| Shortcut                              | Action                           |
| ------------------------------------- | -------------------------------- |
| `Ctrl+N`                              | New note                         |
| `Ctrl+Space`                          | Open a note                      |
| `Ctrl+Shift+E`                        | Note manager                     |
| `Alt+E`                               | Go to the manager, or back       |
| `Alt+L`                               | Show (hold) / hide private note  |
| `Ctrl+S`                              | Save                             |
| `Ctrl+T` / `Ctrl+W`                   | New tab / close tab              |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`         | Next / previous tab              |
| `Ctrl+B` / `Ctrl+I` / `Alt+U`         | Bold / italic / underline        |
| `Ctrl+E`                              | Inline code                      |
| `Ctrl+K`                              | Link                             |
| `Ctrl+Enter`                          | Check or uncheck the task        |
| `/`                                   | Insert a block                   |
| `Tab` / `Shift+Tab`                   | In a table: next / previous cell |
| `Ctrl+Z` / `Ctrl+Shift+Z` or `Ctrl+Y` | Undo / redo                      |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V`        | Copy / cut / paste               |
| `Ctrl+A`                              | Select all                       |
| `Ctrl+D` / `Ctrl+U`                   | Half a screen down / up          |
| `Ctrl+F`                              | Find in the note                 |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0`        | Zoom in / out / back to 100%     |
| `Alt+W`                               | Full width                       |
| `Ctrl+Q`                              | Close Notebook                   |
| `Ctrl+,`                              | Settings                         |
| `F1`                                  | Help                             |
| `j` / `k` or `↓` / `↑`                | In the manager: down / up        |
| `Enter`                               | In the manager: open             |
| `a` / `d`                             | In the manager: new note, folder |
| `r` / `D`                             | In the manager: rename / delete  |
| `↓` / `↑` and `Enter`                 | In "Open a note": choose / open  |

Arrows, `Home`, `End`, `PgUp`, `PgDn`, and the same with `Ctrl` and `Shift`, move and select
as in any text editor.

## 11. After the MVP: Helix motions

They are a **setting, off by default** (FR-43): without it there are no modes. Only moving,
selecting and changing tabs follow Helix. The app is not built around modes: the mouse, the menus
and every shortcut of section 10 work the same in both.

- **FR-46** Two modes, NORMAL and INSERT, and SELECT within the first, with Helix's **selection
  first** model: a motion or a match selects, and then `d` acts on the selection. In NORMAL the
  caret is a block over a character; the status line names the mode.
  - There is **one mode for the whole app**: changing tabs keeps it. The app opens in NORMAL, and
    turning the setting on goes there.
  - With something selected, the caret is over its last character, and motions go from there.
  - `v` goes to **SELECT**, which is NORMAL with motions that extend the selection from where it
    started, both ends in it. The status line says SELECT. `v` or `Esc` goes back to NORMAL with it
    still selected, as `y` and `p` do; `d` once it is deleted, and `i`, `a` and `o` go to INSERT.
  - In SELECT a selection that starts in a cell stays in it; one that starts outside takes tables
    whole. `Ctrl+D` and `Ctrl+U` extend it too.
  - The selection is drawn as wide as the text, and not into its margins.
  - A click puts the caret over the character under the pointer.
  - What `Ctrl+V` pastes goes before that character, or in place of the selection.
- **FR-47** The keys are these and no others:

  | Keys               | Action                                                        |
  | ------------------ | ------------------------------------------------------------- |
  | `h` `j` `k` `l`    | Left, down, up, right                                         |
  | `w` / `b`          | Select up to the next word / back to the start of a word      |
  | `i` / `a` / `o`    | Insert before the selection / after it / on a new line below  |
  | `gg` / `ge`        | First line of the note / its last line                        |
  | `gh` / `gl` / `gs` | First character of the line / its last / its first non-blank  |
  | `gn` / `gp`        | Next / previous tab                                           |
  | `v`                | Go to SELECT, or back to NORMAL                               |
  | `x`                | Select the line, and then the next one too                    |
  | `u` / `U`          | Undo / redo                                                   |
  | `y`                | Copy the selection, or the character under the caret          |
  | `p`                | Paste after the selection                                     |
  | `d`                | Delete the selection, or the character under the caret        |
  | `miw` / `maw`      | Select inside / around the word                               |
  | `mi<char>`         | Select inside the pair `<char>` names, such as `mi(` or `mi"` |
  | `/`                | Find in the note, as `Ctrl+F` (FR-11)                         |
  | `Esc`              | Leave INSERT or SELECT                                        |
  - The arrows move as `h` `j` `k` `l` do. The line of `gh`, `gl` and `gs` is the whole one, however
    many it takes on screen.
  - `d` only deletes: what was copied stays. At the end of a line it joins the next one, with the
    rules of `Delete` beside a table (FR-15) and a block of code (FR-62). Marks left with no text
    go with it.
  - `y` copies to the system's clipboard, as `Ctrl+C`, and leaves the selection as it is. At the end
    of a line, with nothing selected, it does nothing.
  - `p` pastes from there after the selection, or after the character under the caret, and selects
    what it pasted. Text that ends with a line's end, as `x` and `y` copy it, goes under the line. A
    cell takes it all as one line. `Ctrl+V` goes on pasting before the caret, or over the selection.
  - `o` continues a list or the indentation of code, as `Enter` does.
  - `w` and `b` select what they go over, so `wd` deletes a word: `w` takes the spaces after the word
    and `b` those between it and the caret. Words are those of `miw`. With no more text in the line,
    they go on to the next one that has some, and at a table they stop at its nearest cell.
  - `x` takes the end of the line too, so `xd` leaves no empty line. With whole lines selected, it adds
    the next one. A table is taken whole, and so is a block of code when the lines go past it or
    are its fences. In a cell, `x` selects its text.
  - `miw` takes letters, digits and `_`, or signs in a row; over a space it does nothing. `maw`
    takes the spaces after the word too, or those before it when there are none.
  - `mi` with `(`, `[`, `{` or `<`, or what closes it, finds the pair around the caret in the whole
    note, pairs inside it apart. With any other sign, it finds the closest ones to either side in
    the line, and nothing when the caret is over that sign.
  - In a table, `h` `j` `k` `l` `w` `b` go on to the next cell and out of the table, as the arrows do, and
    `o` adds a row under the open one.
- **FR-48** A letter with no meaning in NORMAL does nothing: it is never typed into the note.
  Neither do `Backspace`, `Delete` and `Tab`, nor `Enter` but in a task (FR-69). Formatting with
  nothing selected, and a new link, go to INSERT, where what goes between the marks is written.
  `/` opens the menu of blocks (FR-13) only in INSERT.
- **FR-49** In NORMAL the Markdown marks stay hidden, so the text does not shift as the caret
  moves over it. In INSERT they show as in FR-04.

## 12. Website

- **FR-64** The project has a website, in `docs/`, at `https://marcos-venicius.github.io/notebook/`
  (GitHub Pages, from `docs/` on `main`). It says what Notebook does, shows screenshots of the app
  with invented notes, its main shortcuts, how it works and how to install it, with the version and
  the size of the release binary at the top. It is plain files with no build step, whole without
  JavaScript, and fetches nothing from elsewhere. The modes of Helix are one of the features, said
  to be optional. The sync with Google Drive (section 14) has a section of its own, marked "Coming soon"
  until it is built, which says only what was agreed. The bar and the top of the page lead to it.
- **FR-65** At the top, Notebook's window writes a note by itself, once, when it comes into view: the
  marks turn into a heading, bold, italic, a link and tasks as they are typed, and `/table` makes a
  table. A button skips to the end, and then writes it again. For who asks for less motion, the note
  is there whole and still.
- **FR-66** The site has the app's themes (the desktop's, Sereno Light and Sereno Dark) and languages
  (pt-BR when the browser prefers Portuguese, en-US otherwise), chosen at the top and kept in the
  browser. Images lean toward the mouse, and content appears as the page is scrolled, unless less
  motion is asked for.
- **FR-67** Search engines and shared links get a title, a description, structured data, `robots.txt`,
  a sitemap and a picture of the window (`docs/og.png`, 1200 by 630).
- **FR-90** The site has a privacy policy, `docs/privacy.html`, in both languages, with a link to it at the
  foot of each page. It says what Notebook keeps and where, what it uses of a Google account and what for,
  that it follows Google's policy of limited use, and how to stop and to delete what was sent. A change
  in any of that changes the policy in the same change, and its date.

## 13. Out of scope

- Any Helix key not listed in FR-47: counts, registers, multiple cursors, macros, `:` commands
- A source view or a preview mode
- Auto-save
- Split view (not in the MVP): each tab is one file
- Themes other than the two Sereno ones
- Windows and macOS
- Collaboration, accounts of our own, and sync with anything but Google Drive (section 14)
- Formulas as formatted content (FR-12 keeps them intact)

## 14. Planned: sync with Google Drive

**Of this section, only the sync of the settings (FR-82) is not built.** No
release has the sync: they are built with no credentials until the rest is done. It had a security
review. It is what was agreed. Each requirement moves to the section it
belongs to in the change that makes it true.

It is made for one person who uses Notebook on more than one computer, one at a time. It costs
nothing to them or to the project, and has no server of ours: the notes go from the computer to the
person's own Drive.

- **FR-77** **Connecting.** Sync is off until the user connects a Google account in the settings, and
  without it no request is made. The sign-in opens in the browser. Notebook asks only for access to
  the files that it creates or that the user opens with it (the scope `drive.file`), never to the
  whole Drive. Disconnecting stops the sync and leaves the notes where they are, here and in Drive.
  - So a file that the user puts in the folder of Drive by another way, such as Drive's website, is not
    seen and does not come here. The settings say so while an account is connected, and the help will.
    A note that Notebook sent and that is changed there does come.
  - The browser comes back to a port of this computer, open only during the sign-in, which only the
    answer to that sign-in gets through. The user has ten minutes, and can give up in the settings.
  - Once signed in, Notebook says which account it is, by its email, and asks whether to send the notes
    to it: nothing is sent, and the access is not kept, before the user says so. The account that was
    connected before, signed in again, is not asked about. Giving up at any moment connects nothing.
  - The button to sign in is the one of Google's branding guidelines, which the verification of the app
    asks for: "Sign in with Google", with the logo and the colors that Google gives. The font is the
    interface's.
  - The settings say which account is connected, by its email, when it has to sign in again, and what
    went wrong. A Notebook built with no credentials does not show the sync.
  - Disconnecting forgets the access on this computer alone. It does not ask Google to revoke it, which
    would disconnect the user's other computers too.
  - In Drive, the notes are in a folder named "Notebook", which Notebook makes in "My Drive", with the
    same folders as here. It is known by its ID, so the user may rename it or move it.
  - Notes, folders and the images of `.images` are synced. Other files, such as PDFs, stay on the
    computer, those in `.images` too.
  - On a computer that has notes already, what is on one side alone goes to the other. When both have a
    note with different text, that of Drive keeps the name and the one here stays beside it as a copy,
    named as FR-79 says. Nothing is asked.
  - A small cloud in the top bar shows while there is something to send, no connection or a problem, and
    its tooltip says which. It is struck out when it is not only sending, and a click on it opens the
    settings. With everything up to date there is none.
  - What has a hidden name, or a name that could lead out of the notes folder, is not synced, and
    neither is a link in the notes folder, nor what is reached through one.
  - An account, a notes folder or a folder in Drive that is not the one of the last time is taken as a
    first connection: nothing is deleted on either side. So is a notes folder with nothing in it, which
    may be on a disk that is not there: the notes come back to it from Drive. And so is a folder in it
    where another disk was the last time and is not now.
  - What cannot be read here, such as a folder with no permission, is never taken as deleted: it stays
    as it is on both sides, the rest is synced, and the cloud says that something is wrong.
  - Drive lets several files have the same name in a folder, as when two computers make one at once. The
    first keeps the name, the others get a number, as "Name 2", and all come. One that has the same
    in it as the first goes to the trash of Drive. Folders with the same name are taken as one.
- **FR-78** **Checking.** Notebook looks for changes in Drive when it opens and when its window gets the
  focus, in the background: notes can be edited meanwhile.
  - A note that is in no tab, with nothing here left to send, is updated by itself.
  - What Drive lists is looked at again right before anything here is replaced or deleted, and so is what
    is here. What does not come whole is not written.
- **FR-79** **A note changed on another computer.** When a note in a tab has changed in Drive, that note,
  and no other, cannot be edited until it is reloaded. A bar over it, as that of FR-34, says that it
  changed on another computer and has a "Reload" button.
  - When there is something here that was not sent, unsaved changes included, reloading first keeps
    it as a copy beside the note, named after it, the computer and the day. Nothing written is lost
    without a word.
  - The caret still goes through a note that cannot be edited, and its text can be selected, copied
    and saved.
  - The note here stays in its place until all of the other has come. When it does not come as Drive says
    it is, nothing here changes, the cloud says that something is wrong, and it is tried again.
  - While the note comes, the bar says so. With no connection it goes on so until it comes: the cloud
    in the top bar says what is wrong.
  - When its file here was also changed by another program, the bar of FR-34 comes first.
  - Disconnecting the account frees the notes that wait, as they are here.
  - A note in a tab that was moved or deleted on another computer stays as it is here until its tab is
    closed.
- **FR-80** **Sending.** Saving a note (FR-30) sends it five seconds later, so that saving again and again
  sends it once. What is not saved is not sent.
  - Before it is sent, Notebook checks that the note has not changed in Drive since the last time. If
    it has, it is not written over: FR-79 applies.
  - When two computers send the same note at once, the text that was written over is brought back from
    Drive as a copy beside it, named as FR-79 says. One deleted elsewhere right as it is sent, or
    changed right as it is deleted, comes back.
  - With no connection, notes are edited and saved as always, and sent when it is back.
    What did not go for any other reason is tried again too, every 30 seconds. One file that cannot go
    does not keep the others from it.
  - Closing Notebook with something left to send hides the window and waits up to five seconds for it.
    What does not go then goes the next time it opens.
  - The images of `.images` (FR-84) are sent and received with the notes. They never change, so there
    is nothing in them to reload.
  - Cleaning unused images (FR-88) first gets what changed in Drive, since a note of another computer
    may have one of them, and does nothing without a connection. Those cleaned go to the trash of
    Drive too.
    - It looks at Drive both before saying how many there are and before cleaning them. A dialog says so
      meanwhile, and can be canceled.
    - Nothing is cleaned either when something could not be synced, or when a note in a tab waits to be
      reloaded (FR-79): what it has in Drive is not known. A dialog says which.
    - While an account is connected, an image that came in less than seven days ago, by the date in its
      name, stays: a note not saved yet on another computer may have it. The dialog says how many.
- **FR-81** **Folders, names and deleted notes.** New folders, and notes and folders renamed or moved,
  are the same on every computer. A note deleted on another computer goes to the system's trash
  here, unless it has something that was not sent, and then it stays. One deleted here goes to the
  trash of Drive. Nothing is deleted for good.
  - A folder renamed or moved here is renamed or moved in Drive as it is, with all that is in it there.
    It is known by a note or an image that is as it was, at the same place in it. One with none is made
    again in Drive with its new name, and the old one goes to the trash.
  - A folder deleted on one side stays where there is a note or an image in it that is new or changed.
  - A folder deleted here goes to the trash of Drive with all that is in it there, files that Notebook
    does not sync or cannot see included. One deleted in Drive stays here while it has other files.
  - A note deleted and made again with the same name on another computer takes the place of the one
    here, which goes to the trash.
  - A private note (FR-70) that is moved or renamed on another computer goes on private here, and so
    does the copy of one that changed on both. One renamed and changed before it was sent does too, when
    half of its words or more are the same.
  - The copy of a note that changed on both sides is sent to Drive in the same sync that makes it.
- **FR-82** **Private notes and settings.**
  - Which notes are private (FR-70) is the same on every computer. Making a note private, or no longer
    so, on one does it on the others the next time they sync. The first time that two computers meet, a
    note private on one of them is private on both.
  - A private note never comes to a computer before it is known to be private. One that is showing in a
    tab hides at once when it becomes private on another computer. One that is no longer private there
    goes on private here while it is in a tab, so that it does not show by itself.
  - In Drive, the file of a private note has a mark that Drive does not show, and that only Notebook
    reads. The note itself is kept as it is, readable to who has the account.
  - When it is not clear which note is which, such as one that each computer renamed in its own way
    before they synced, what may be the private one is private. A new note with just what a private one
    had, which is no longer where it was, is taken as that one.
  - With an account connected, a private note that another program renames or moves goes on private.
    Without one, it does not (FR-70).
  - Not built yet: the settings that an export has (FR-75) are to be the same on every computer.
- **NFR-10** **Credentials.** What gives access to a user's Drive is kept only on their computer, in the
  system's keyring, and never in the repository, a log or an export. The sign-in uses PKCE. The
  libraries for HTTPS and for the keyring need no system package beyond those Notebook already asks for.
  - The client ID and the client secret of the project's Google app are not in the repository, which
    Google's policies forbid. The release's workflow has them, as secrets of GitHub Actions, and puts
    them in the binary it builds (NFR-09). They are no secret to who has the binary, as Google says of
    any desktop app: by themselves they give access to no one's Drive.
  - Who builds Notebook from the source gives credentials of their own to have the sync, and without
    them Notebook has none.
  - Where there is no keyring, or it stays locked, nothing is written to a file in its place: sync works,
    and the sign-in is asked for each time Notebook opens. The settings say why, and that installing a
    keyring avoids it.

## 15. Open items

None now.
