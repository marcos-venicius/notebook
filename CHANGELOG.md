# Changelog

What changed in each version of Notebook. `REQUIREMENTS.md` says what Notebook does today;
this file is the record of how it got there.

Versions follow [Semantic Versioning](https://semver.org):

- **Major**: something that worked stops working, or works differently: an option of the command
  line removed, a shortcut taken away or moved to another key, a note saved differently.
- **Minor**: something new, with nothing old changed.
- **Patch**: a fix, and nothing to learn.

Work is recorded under `## Unreleased` as it lands. A release renames that heading to
`## X.Y.Z — YYYY-MM-DD` and is tagged `vX.Y.Z`.

## 2.1.0 — 2026-12-29

- Sync with Google Drive: connect an account in the settings, and your notes, their folders and their
  images are the same on all your computers. It is optional and costs nothing, and the notes go straight
  to a folder of your own Drive.
- A note changed on two computers is kept twice, and one changed on another while it is open here
  offers to reload.
- With an account connected, which notes are private is the same on all your computers. They are readable
  in Drive, as any other.
- A right click on a tab closes it, the others, those to its right or to its left, or all of them. The
  menu only had whether its note is private.
- `Tab`, and a change to a numbered list, no longer leave behind what is inside an item. It happened now
  and then, in a long note or with the computer busy.

## 2.0.1 — 2026-12-28

- Installing takes one line in a terminal, with no clone, no Rust and nothing to build: `install.sh`
  downloads the binary of the latest release. Run it again to update. In a clone, `./install.sh` now
  does that too, and `./install.sh --build` builds from the source.

## 2.0.0 — 2026-12-28

- A lock button in the tab strip makes the note on screen private, or no longer so, and shows which it
  is.
- A private note is shown by holding `Alt+L`, or the button in its tab, for a second, instead of typing
  `unlock`. Pressing `Alt+L` hides it at once.
- A private note hides by itself after five minutes with nothing done in it.
- `Alt+L` no longer makes a note private: that is done by the lock button and the menus. A note has to
  be showing to stop being private.
- Images show in the note, at their own size and following the zoom: PNG, JPEG, GIF, WebP and SVG, of your
  computer or of the internet.
- Put an image in a note by pasting it, by pasting or dropping image files, or with "Image" in the `/`
  menu. It is copied to a folder kept with your notes, which an export takes too, and still shows when
  the note is moved or opened in another program. While you drag, a mark shows where it will go.
- Click an image to see it over the whole window: the wheel zooms, and dragging moves it.
- "Bring to Notebook", over an image from another folder or the internet, copies it to that folder.
  It is optional: for having the image with your notes, and offline.
- "Clean up unused images…" in the settings sends the images that no note has to the trash.

## 1.1.0 — 2026-12-25

- Export your notes and settings to one zip file, and import it in another machine, from the settings
  or on the first run. The folders, the private notes and the theme come along, and you choose what
  to do with each file that is different there.
- The language setting has a "System" option, the default: it follows the system's language, or uses
  English when that is neither English nor Portuguese.
- The settings show which version of Notebook this is.
- `Ctrl+Q` closes Notebook, as the window's button does.

## 1.0.0 — 2026-12-24

- Notebook opens a window, in English or Portuguese, light or dark, following the system.
- Write a note and see it formatted as you type: headings, quotes, dividers, bold, italic,
  underline, links, and bulleted, numbered and task lists. The Markdown marks show only where the
  caret is.
- Type `/` in an empty line to insert a heading, a list, a table and more, by its name in English
  or Portuguese.
- Tables: write in the cells, go through them with `Tab`, add rows and columns with the `+` at the
  table's edges, and right-click a cell to insert, align or delete.
- Each note is a tab: `Ctrl+N` or `Ctrl+T` opens a new one, `Ctrl+W` closes it, `Ctrl+Tab` and
  `Ctrl+Shift+Tab` go through them, and dragging reorders them.
- The first run asks where to keep your notes.
- The note manager, opened with `Ctrl+Shift+E`, shows your notes and folders: create, rename and
  delete them there, by mouse or keyboard, search them by name, and drag them to another folder.
  What is deleted or replaced goes to the system's trash.
- `Ctrl+Space` opens a note by name, with a preview of it.
- `Ctrl+S` saves the note, a new one as "Untitled" in your notes folder. A dot in the tab and in
  the manager marks unsaved changes, and closing asks what to do with them.
- When another program changes or deletes an open note, a bar says so and offers to reload it.
- `Ctrl+B`, `Ctrl+I`, `Alt+U` and `Ctrl+K` for bold, italic, underline and links, `Tab` and
  `Shift+Tab` for list items, `Ctrl+Z` and `Ctrl+Shift+Z` or `Ctrl+Y` to undo and redo, `Ctrl+D`
  and `Ctrl+U` to move half a screen, and `Ctrl+click` to open a link, to a web page
  or to another note.
- Zoom with `Ctrl++`, `Ctrl+-` or `Ctrl` and the mouse wheel, with no limit either way: the text
  follows the width of the window and, from far away, flows into columns side by side.
- Code: `` `text` `` or `Ctrl+E` in a line, and blocks opened by ` ``` ` or the `/` menu, colored in
  shell, JSON, JavaScript, TypeScript, HTML, CSS, Python, Rust, Go, SQL, YAML, TOML, C and C++.
- A button at the top, or `Alt+W`, has the text take the whole width of the window.
- `Ctrl+F` finds text in the note, ignoring case and accents.
- For those who use Helix, a setting gives notes its NORMAL, INSERT and SELECT modes, with a short list of its
  keys to move, select, copy, paste and delete. It is off until you turn it on.
- `Ctrl+,` opens the settings: language, theme, Helix keys and notes folder. Changes apply at once.
- `F1` opens the help, which explains the whole app and has a search. `notebook --help` lists the
  shortcuts.
- The status line shows the note's folder and name, and its word count.
- Notebook opens as it was closed: the tabs, how each note was being read, the note manager and the
  size of the window. Opening it again while it is open brings its window to the front.
- `notebook` hands the terminal back at once; `--foreground` keeps it attached.
- `install.sh` builds and installs Notebook, with its icon and its entry in the launcher, and
  `uninstall.sh` removes them, leaving your notes and settings alone.
- Notebook has a website, in English and Portuguese, at
  <https://marcos-venicius.github.io/notebook/>.
- `Ctrl+Enter` checks or unchecks the task the caret is in; with the keys of Helix, so does `Enter`
  in NORMAL.
- In the note manager, notes have an icon, and `a`, `d`, `r` and `D` make a note, make a folder,
  rename and delete. `Alt+E` goes to the manager and back to the note, without closing it.
- Every tab shows its borders, not only the current one.
- A note can be locked with `Alt+L`, or by a right click on its tab or in the note manager, so that it
  is not shown by accident. Its tab then asks you to type `unlock`, and it has no preview. This is no
  encryption: the file stays as it is.
