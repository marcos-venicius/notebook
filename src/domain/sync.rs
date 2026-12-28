//! What the sync does (FR-78 to FR-81): it compares what is here, what is in
//! Drive and what both had the last time, and says each step to make them the
//! same. Paths are from the notes folder, with `/` between folders.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::images::FOLDER;

/// A note, an image or a folder, on one side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A folder.
    Folder,
    /// A file, with a code of what is in it.
    File(String),
}

/// What is here, by path.
pub type Here = BTreeMap<String, Item>;

/// What is in Drive, by path, each with its ID.
pub type There = BTreeMap<String, (String, Item)>;

/// A file or a folder as Drive lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its ID.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The ID of the folder it is in.
    pub parent: String,
    /// What it is.
    pub item: Item,
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Both sides are the same here, which is to be remembered.
    Learn(String),
    /// It is on neither side any more.
    Forget(String),
    /// What moved here moves in Drive, from the first path to the second.
    MoveThere(String, String),
    /// What moved in Drive moves here, from the first path to the second.
    MoveHere(String, String),
    /// Goes to Drive, in place of what is there, if anything.
    Send(String),
    /// Comes from Drive, in place of what is here, if anything.
    Fetch(String),
    /// Changed on both sides: that of Drive keeps the path, and the one here
    /// is kept beside it.
    Clash(String),
    /// Goes to the trash of Drive.
    TrashThere(String),
    /// Goes to the trash of this computer.
    TrashHere(String),
}

/// Where each of `files` is, from the folder of ID `root`. Left out is what
/// is not under it, and what has a name that cannot be the one of a file
/// here: it could be written outside of the notes folder. Of those with the
/// same path, one alone is kept: the first by ID, on every computer.
#[must_use]
pub fn placed(files: &[Listed], root: &str) -> There {
    let mut inside: HashMap<&str, Vec<&Listed>> = HashMap::new();
    for file in files {
        inside.entry(&file.parent).or_default().push(file);
    }
    let mut there = There::new();
    let mut folders = vec![(root, String::new())];
    while let Some((id, way)) = folders.pop() {
        // Taken out, so that a folder inside itself is looked into once.
        let mut found = inside.remove(id).unwrap_or_default();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        for file in found {
            let path = format!("{way}{}", file.name);
            if !is_synced(&path, file.item == Item::Folder) || there.contains_key(&path) {
                continue;
            }
            if file.item == Item::Folder {
                folders.push((&file.id, format!("{path}/")));
            }
            there.insert(path, (file.id.clone(), file.item.clone()));
        }
    }
    there
}

/// Whether what is at `path` is synced: notes, folders, and the images in the
/// folder of images. What is hidden is not, and neither is a name that would
/// lead somewhere else, or that is not text.
#[must_use]
pub fn is_synced(path: &str, folder: bool) -> bool {
    let (way, name) = path.rsplit_once('/').unwrap_or(("", path));
    let is_plain = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && !name.contains(['\\', '\0', '\n', '\r', char::REPLACEMENT_CHARACTER])
    };
    if way == FOLDER {
        return !folder && is_plain(name);
    }
    if folder && path == FOLDER {
        return true;
    }
    let is_way_plain = way.is_empty() || way.split('/').all(is_plain);
    let is_note = name.to_ascii_lowercase().ends_with(".md");
    is_way_plain && is_plain(name) && (folder || is_note)
}

/// The steps that make `here` and `there` the same, in the order to do them.
/// `known` is what both had the last time.
#[must_use]
pub fn plan(here: &Here, there: &There, known: &There) -> Vec<Step> {
    let mut steps = Vec::new();
    let (here, there, known) = moves(here, there, known, &mut steps);
    let paths: BTreeSet<&String> = here
        .keys()
        .chain(there.keys())
        .chain(known.keys())
        .collect();
    let mut changes = Vec::new();
    // What one side alone has no more, and whether it is still here.
    let mut gone = Vec::new();
    for path in paths {
        let ours = here.get(path);
        let theirs = there.get(path).map(|(_, item)| item);
        let before = known.get(path).map(|(_, item)| item);
        let path = path.clone();
        if ours == theirs {
            match ours {
                None => changes.push(Step::Forget(path)),
                // Also when it is another file of Drive's, with the same in it.
                Some(_) if there.get(&path) != known.get(&path) => changes.push(Step::Learn(path)),
                Some(_) => {}
            }
        } else if ours == before {
            match theirs {
                Some(_) => changes.push(Step::Fetch(path)),
                None => gone.push((path, true)),
            }
        } else if theirs == before {
            match ours {
                Some(_) => changes.push(Step::Send(path)),
                None => gone.push((path, false)),
            }
        } else {
            // Changed on both sides. What is gone on one stays on the other.
            changes.push(match (ours, theirs) {
                (None, _) => Step::Fetch(path),
                (_, None) => Step::Send(path),
                _ => Step::Clash(path),
            });
        }
    }
    // One with something in it that stays is made again on the side that has it
    // no more.
    let going: BTreeSet<String> = gone.iter().map(|(path, _)| path.clone()).collect();
    let stays = |folder: &str, side: Vec<&String>| {
        let way = format!("{folder}/");
        side.into_iter()
            .any(|path| path.starts_with(&way) && !going.contains(path))
    };
    let mut kept = Vec::new();
    let mut trashed = Vec::new();
    for (path, is_here) in gone {
        if is_here && stays(&path, here.keys().collect()) {
            kept.push(Step::Send(path));
        } else if !is_here && stays(&path, there.keys().collect()) {
            kept.push(Step::Fetch(path));
        } else if is_here {
            trashed.push(Step::TrashHere(path));
        } else {
            trashed.push(Step::TrashThere(path));
        }
    }
    // What is inside a folder goes before it.
    trashed.reverse();
    // Folders are made before what goes in them.
    steps.extend(kept);
    steps.extend(changes);
    steps.extend(trashed);
    steps
}

/// Finds what moved on one side alone, adds those steps to `steps`, and gives
/// the sides as they are once that is done.
fn moves(here: &Here, there: &There, known: &There, steps: &mut Vec<Step>) -> (Here, There, There) {
    let (mut here, mut there, mut known) = (here.clone(), there.clone(), known.clone());
    let files: Vec<(String, (String, Item))> = known
        .iter()
        .filter(|(_, (_, item))| *item != Item::Folder)
        .map(|(path, it)| (path.clone(), it.clone()))
        .collect();
    for (from, (id, item)) in files {
        let is_as_it_was = here.get(&from) == Some(&item);
        let is_in_drive = there.get(&from).is_some_and(|(now, _)| *now == id);
        if is_as_it_was && !there.contains_key(&from) {
            let to = there.iter().find(|(_, (now, _))| *now == id);
            let Some(to) = to.map(|(to, _)| to.clone()) else {
                continue;
            };
            if !here.contains_key(&to) && !known.contains_key(&to) {
                here.remove(&from);
                here.insert(to.clone(), item.clone());
                known.remove(&from);
                known.insert(to.clone(), (id, item));
                steps.push(Step::MoveHere(from, to));
            }
        } else if is_in_drive && !here.contains_key(&from) {
            let is_new = |path: &String| !known.contains_key(path) && !there.contains_key(path);
            let to = here.iter().find(|(path, it)| **it == item && is_new(path));
            let Some(to) = to.map(|(to, _)| to.clone()) else {
                continue;
            };
            if let Some(it) = there.remove(&from) {
                there.insert(to.clone(), it);
            }
            known.remove(&from);
            known.insert(to.clone(), (id, item));
            steps.push(Step::MoveThere(from, to));
        }
    }
    (here, there, known)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path that ends in `/` is of a folder; any other is a file, with what
    /// is in it after `=`.
    fn item(text: &str) -> (String, Item) {
        match text.split_once('=') {
            Some((path, sum)) => (path.to_owned(), Item::File(sum.to_owned())),
            None => (text.trim_end_matches('/').to_owned(), Item::Folder),
        }
    }

    fn here(items: &[&str]) -> Here {
        items.iter().map(|text| item(text)).collect()
    }

    /// The same with the ID before a `:`; the path when there is none.
    fn there(items: &[&str]) -> There {
        let each = |text: &&str| {
            let (id, text) = text
                .split_once(':')
                .map_or((None, *text), |(a, b)| (Some(a), b));
            let (path, item) = item(text);
            let id = id.unwrap_or(&path).to_owned();
            (path, (id, item))
        };
        items.iter().map(each).collect()
    }

    fn planned(ours: &[&str], theirs: &[&str], before: &[&str]) -> Vec<Step> {
        plan(&here(ours), &there(theirs), &there(before))
    }

    fn path(text: &str) -> String {
        text.to_owned()
    }

    #[test]
    fn with_nothing_changed_there_is_nothing_to_do() {
        let same = ["A/", "A/a.md=1", "b.md=2"];
        assert_eq!(planned(&same, &same, &same), []);
        assert_eq!(planned(&[], &[], &[]), []);
    }

    #[test]
    fn what_changed_on_one_side_goes_to_the_other() {
        let (old, new) = (["a.md=1"], ["a.md=2"]);
        assert_eq!(planned(&new, &old, &old), [Step::Send(path("a.md"))]);
        assert_eq!(planned(&old, &new, &old), [Step::Fetch(path("a.md"))]);
    }

    #[test]
    fn what_is_new_goes_to_the_other_after_its_folder() {
        let new = ["A/", "A/B/", "A/B/a.md=1"];
        let paths = ["A", "A/B", "A/B/a.md"].map(path);
        assert_eq!(planned(&new, &[], &[]), paths.clone().map(Step::Send));
        assert_eq!(planned(&[], &new, &[]), paths.map(Step::Fetch));
    }

    #[test]
    fn what_changed_on_both_sides_is_not_written_over() {
        let clash = [Step::Clash(path("a.md"))];
        assert_eq!(planned(&["a.md=2"], &["a.md=3"], &["a.md=1"]), clash);
        // As on the first time.
        assert_eq!(planned(&["a.md=2"], &["a.md=3"], &[]), clash);
        // A folder where the other has a file.
        assert_eq!(planned(&["a.md/"], &["a.md=3"], &[]), clash);
    }

    #[test]
    fn what_is_the_same_on_both_sides_is_only_remembered() {
        let learn = [Step::Learn(path("a.md"))];
        assert_eq!(planned(&["a.md=2"], &["a.md=2"], &["a.md=1"]), learn);
        assert_eq!(planned(&["a.md=2"], &["a.md=2"], &[]), learn);
        assert_eq!(planned(&["a.md=2"], &["x:a.md=2"], &["y:a.md=2"]), learn);
        let forget = [Step::Forget(path("a.md"))];
        assert_eq!(planned(&[], &[], &["a.md=1"]), forget);
    }

    #[test]
    fn what_was_deleted_on_one_side_goes_to_the_trash_of_the_other() {
        let old = ["A/", "A/a.md=1", "A/b.md=1"];
        let gone = ["A/b.md", "A/a.md", "A"].map(path);
        assert_eq!(planned(&[], &old, &old), gone.clone().map(Step::TrashThere));
        assert_eq!(planned(&old, &[], &old), gone.map(Step::TrashHere));
    }

    #[test]
    fn what_was_deleted_on_one_side_and_changed_on_the_other_stays() {
        assert_eq!(
            planned(&["a.md=2"], &[], &["a.md=1"]),
            [Step::Send(path("a.md"))]
        );
        assert_eq!(
            planned(&[], &["a.md=2"], &["a.md=1"]),
            [Step::Fetch(path("a.md"))]
        );
    }

    #[test]
    fn a_folder_deleted_stays_with_what_is_new_in_it() {
        let old = ["A/", "A/a.md=1"];
        let new = ["A/", "A/a.md=1", "A/b.md=1"];
        let [folder, note, added] = ["A", "A/a.md", "A/b.md"].map(path);
        assert_eq!(
            planned(&new, &[], &old),
            [
                Step::Send(folder.clone()),
                Step::Send(added.clone()),
                Step::TrashHere(note.clone())
            ]
        );
        assert_eq!(
            planned(&[], &new, &old),
            [
                Step::Fetch(folder),
                Step::Fetch(added),
                Step::TrashThere(note)
            ]
        );
        // One whose name only starts the same is another.
        let old = ["A/", "AB/", "AB/a.md=1"];
        assert_eq!(
            planned(&["AB/", "AB/a.md=1"], &old, &old),
            [Step::TrashThere(path("A"))]
        );
    }

    #[test]
    fn what_moved_on_one_side_moves_on_the_other() {
        let old = ["1:a.md=1", "A/"];
        let moved = |step: fn(String, String) -> Step| [step(path("a.md"), path("A/b.md"))];
        assert_eq!(
            planned(&["A/", "A/b.md=1"], &old, &old),
            moved(Step::MoveThere)
        );
        assert_eq!(
            planned(&["A/", "a.md=1"], &["A/", "1:A/b.md=1"], &old),
            moved(Step::MoveHere)
        );
    }

    #[test]
    fn what_moved_and_changed_in_drive_does_both_here() {
        assert_eq!(
            planned(&["a.md=1"], &["1:b.md=2"], &["1:a.md=1"]),
            [
                Step::MoveHere(path("a.md"), path("b.md")),
                Step::Fetch(path("b.md"))
            ]
        );
    }

    #[test]
    fn nothing_moves_over_something_else() {
        // There is another here by that name.
        assert_eq!(
            planned(&["a.md=1", "b.md=9"], &["1:b.md=1"], &["1:a.md=1"]),
            [Step::Clash(path("b.md")), Step::TrashHere(path("a.md"))]
        );
        // What changed here before it moved there stays, as a new one.
        assert_eq!(
            planned(&["a.md=2"], &["1:b.md=1"], &["1:a.md=1"]),
            [Step::Send(path("a.md")), Step::Fetch(path("b.md"))]
        );
        // What has the same in it, but was there already, is not it.
        assert_eq!(
            planned(
                &["b.md=1"],
                &["1:a.md=1", "2:b.md=1"],
                &["1:a.md=1", "2:b.md=1"]
            ),
            [Step::TrashThere(path("a.md"))]
        );
        assert_eq!(
            planned(&["b.md=1"], &["1:a.md=1", "2:b.md=1"], &["1:a.md=1"]),
            [Step::Learn(path("b.md")), Step::TrashThere(path("a.md"))]
        );
    }

    fn listed(id: &str, parent: &str, text: &str) -> Listed {
        let (name, item) = item(text);
        Listed {
            id: path(id),
            name,
            parent: path(parent),
            item,
        }
    }

    #[test]
    fn files_of_drive_are_placed_from_the_folder_of_the_notes() {
        let files = [
            listed("3", "2", "a.md=1"),
            listed("2", "1", "B/"),
            listed("1", "root", "A/"),
            listed("4", "root", ".images/"),
            listed("5", "4", "x.png=2"),
            listed("6", "elsewhere", "b.md=1"),
        ];
        assert_eq!(
            placed(&files, "root"),
            there(&[
                "1:A/",
                "2:A/B/",
                "3:A/B/a.md=1",
                "4:.images/",
                "5:.images/x.png=2"
            ])
        );
    }

    #[test]
    fn of_two_with_the_same_path_every_computer_takes_the_same() {
        let (one, two) = (listed("1", "r", "a.md=1"), listed("2", "r", "a.md=2"));
        let expected = there(&["1:a.md=1"]);
        assert_eq!(placed(&[one.clone(), two.clone()], "r"), expected);
        assert_eq!(placed(&[two, one], "r"), expected);
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_notes_folder() {
        for name in [
            "..",
            ".",
            "",
            "../a.md",
            "/etc/a.md",
            "..\\a.md",
            "a\0.md",
            "a\n.md",
        ] {
            for kind in ["=1", "/"] {
                let mut file = listed("1", "r", "a=1");
                name.clone_into(&mut file.name);
                if kind == "/" {
                    file.item = Item::Folder;
                }
                let inside = listed("2", "1", "a.md=1");
                assert_eq!(placed(&[file, inside], "r"), There::new(), "{name:?}{kind}");
            }
        }
    }

    #[test]
    fn a_folder_inside_itself_ends() {
        let files = [listed("1", "r", "A/"), listed("r", "1", "B/")];
        assert_eq!(placed(&files, "r"), there(&["1:A/", "r:A/B/"]));
    }

    #[test]
    fn notes_folders_and_the_images_of_notebook_are_synced() {
        for note in ["a.md", "A/B/a.MD", ".images/a.png", "é a.md"] {
            assert!(is_synced(note, false), "{note}");
        }
        for other in [
            "a.pdf",
            ".a.md",
            ".git/a.md",
            "A/.b/a.md",
            ".images",
            ".images/.a.png",
            ".md",
            ".images/A/a.png",
            "A/.images/a.png",
            "a.md/",
            "A//a.md",
            "md",
        ] {
            assert!(!is_synced(other, false), "{other}");
        }
        for folder in ["A", "A/B.c", ".images"] {
            assert!(is_synced(folder, true), "{folder}");
        }
        for other in [".git", "A/.images", ".images/A", "A/.b/C", "../A"] {
            assert!(!is_synced(other, true), "{other}");
        }
    }
}
