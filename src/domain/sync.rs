//! What the sync does (FR-78 to FR-81): it compares what is here, what is in
//! Drive and what both had the last time, and says each step to make them the
//! same. Paths are from the notes folder, with `/` between folders.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::images::{FOLDER, is_image};
use super::names::first_free;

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

/// Something that makes the files of Drive have one path each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fix {
    /// What has this ID takes a name, and goes from a folder to another, or
    /// stays in it when both are the same.
    Place {
        /// Its ID.
        id: String,
        /// The name.
        name: String,
        /// The ID of the folder it is in.
        from: String,
        /// The ID of the folder it goes to.
        to: String,
    },
    /// The file of this ID has the same in it as another of the same path, and
    /// goes to the trash of Drive.
    Drop(String, Item),
}

/// What is in the folder of the notes in Drive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placed {
    /// Each thing by its path, as it is once `fixes` are done.
    pub there: There,
    /// What Drive has otherwise, to be done to it.
    pub fixes: Vec<Fix>,
    /// The IDs of other folders that are at the path of one.
    pub twins: BTreeMap<String, Vec<String>>,
}

/// Where each of `files` is, from the folder of ID `root`. Left out is what
/// is not under it, and what has a name that cannot be the one of a file
/// here: it could be written outside of the notes folder.
///
/// Drive lets several things have one path. Of files, the first by ID keeps it,
/// and the others get names of their own, or go when they are the same. Folders
/// are taken as one, of all that is in them. It comes out the same on every
/// computer.
#[must_use]
pub fn placed(files: &[Listed], root: &str) -> Placed {
    let mut inside: HashMap<&str, Vec<&Listed>> = HashMap::new();
    for file in files {
        inside.entry(&file.parent).or_default().push(file);
    }
    let mut placed = Placed::default();
    // Each folder by its path, with its IDs.
    let mut folders = BTreeMap::from([(String::new(), vec![root])]);
    while let Some((way, ids)) = folders.pop_first() {
        // Taken out, so that a folder inside itself is looked into once.
        let found = ids.iter().filter_map(|id| inside.remove(id));
        let mut found: Vec<&Listed> = found.flatten().collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        let mut others = Vec::new();
        for file in found {
            let path = format!("{way}{}", file.name);
            let is_folder = file.item == Item::Folder;
            if !is_synced(&path, is_folder) {
                continue;
            }
            match placed.there.get(&path).map(|(_, item)| item) {
                None => {
                    if is_folder {
                        folders.insert(format!("{path}/"), vec![&file.id]);
                    }
                    placed.put(path, file, &file.name, ids[0]);
                }
                Some(Item::Folder) if is_folder => {
                    if let Some(ids) = folders.get_mut(&format!("{path}/")) {
                        ids.push(&file.id);
                    }
                    placed.twins.entry(path).or_default().push(file.id.clone());
                }
                Some(item) if *item == file.item => {
                    let fix = Fix::Drop(file.id.clone(), file.item.clone());
                    placed.fixes.push(fix);
                }
                Some(_) => others.push(file),
            }
        }
        for file in others {
            let (stem, extension) = match file.name.rsplit_once('.') {
                Some((stem, extension)) => (stem, format!(".{extension}")),
                None => (file.name.as_str(), String::new()),
            };
            let named = |stem: &str| format!("{stem}{extension}");
            let is_taken = |stem: &str| {
                let path = format!("{way}{}", named(stem));
                placed.there.contains_key(&path)
            };
            let name = named(&first_free(stem, is_taken));
            let path = format!("{way}{name}");
            if file.item == Item::Folder {
                folders.insert(format!("{path}/"), vec![&file.id]);
            }
            placed.put(path, file, &name, ids[0]);
        }
    }
    placed
}

impl Placed {
    /// Has `file` at `path`, with this name in the folder of ID `to`.
    fn put(&mut self, path: String, file: &Listed, name: &str, to: &str) {
        if file.name != name || file.parent != to {
            self.fixes.push(Fix::Place {
                id: file.id.clone(),
                name: name.to_owned(),
                from: file.parent.clone(),
                to: to.to_owned(),
            });
        }
        let at = (file.id.clone(), file.item.clone());
        self.there.insert(path, at);
    }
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
        return !folder && is_plain(name) && is_image(name);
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

/// Whether `one` and `other` have half of their words or more in common: a note
/// and what became of it.
#[must_use]
pub fn is_like(one: &[u8], other: &[u8]) -> bool {
    let words = |bytes: &[u8]| -> BTreeSet<Vec<u8>> {
        let words = bytes.split(u8::is_ascii_whitespace).map(<[u8]>::to_vec);
        words.filter(|word| !word.is_empty()).collect()
    };
    let (one, other) = (words(one), words(other));
    let common = one.intersection(&other).count();
    common > 0 && common * 2 >= one.len().max(other.len())
}

/// Has what `items` have at `from`, and all that is in it, at `to`.
pub fn carry<T>(items: &mut BTreeMap<String, T>, from: &str, to: &str) {
    let all = std::mem::take(items).into_iter();
    let moved = all.map(|(path, it)| {
        if is_in(&path, from) {
            (format!("{to}{}", &path[from.len()..]), it)
        } else {
            (path, it)
        }
    });
    *items = moved.collect();
}

/// Finds the folders that moved here, so that each moves in Drive at once, with
/// all that is in it. One is known by a file that is at the same place in it.
fn folder_moves(here: &Here, there: &mut There, known: &mut There, steps: &mut Vec<Step>) {
    let mut files: HashMap<&str, Vec<&String>> = HashMap::new();
    for (path, item) in here {
        if let Item::File(sum) = item {
            files.entry(sum).or_default().push(path);
        }
    }
    // By where they go, so that a folder goes before what goes into it.
    while let Some((to, from)) = folder_to_move(here, &files, there, known) {
        carry(there, &from, &to);
        carry(known, &from, &to);
        steps.push(Step::MoveThere(from, to));
    }
}

/// The first folder that moved here, by where it goes: there, and from where.
/// `files` has the paths of the files here, by what is in them.
fn folder_to_move(
    here: &Here,
    files: &HashMap<&str, Vec<&String>>,
    there: &There,
    known: &There,
) -> Option<(String, String)> {
    let is_free = |to: &str| {
        let mut taken = known.keys().chain(there.keys());
        here.contains_key(to) && !taken.any(|path| is_in(path, to))
    };
    let gone = known.iter().filter(|(path, it)| {
        it.1 == Item::Folder && !here.contains_key(*path) && there.get(*path) == Some(it)
    });
    let moves = gone.filter_map(|(from, _)| {
        let to = known.iter().find_map(|(path, (_, item))| {
            let Item::File(sum) = item else {
                return None;
            };
            let rest = path.strip_prefix(from).filter(|it| it.starts_with('/'))?;
            let mut to = files.get(sum.as_str())?.iter();
            to.find_map(|path| path.strip_suffix(rest).filter(|to| is_free(to)))
        });
        Some((to?.to_owned(), from.clone()))
    });
    moves.min()
}

/// Whether `path` is `folder` or is in it.
#[must_use]
pub fn is_in(path: &str, folder: &str) -> bool {
    let rest = path.strip_prefix(folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Finds what moved on one side alone, adds those steps to `steps`, and gives
/// the sides as they are once that is done.
fn moves(here: &Here, there: &There, known: &There, steps: &mut Vec<Step>) -> (Here, There, There) {
    let (mut here, mut there, mut known) = (here.clone(), there.clone(), known.clone());
    folder_moves(&here, &mut there, &mut known, steps);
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
    fn a_folder_that_moved_here_moves_with_all_that_is_in_it() {
        let old = ["A/", "A/a.md=1", "A/b.md=2"];
        let step = Step::MoveThere(path("A"), path("B"));
        assert_eq!(planned(&["B/", "B/a.md=1", "B/b.md=2"], &old, &old), [step]);
        // One copied is still where it was.
        let both = ["A/", "A/a.md=1", "A/b.md=2", "B/", "B/a.md=1"];
        assert_eq!(
            planned(&both, &old, &old),
            [Step::Send(path("B")), Step::Send(path("B/a.md"))]
        );
        // What goes into a folder that both have does not take its place.
        let old = ["A/", "A/a.md=1", "B/", "B/b.md=2"];
        assert_eq!(
            planned(&["B/", "B/a.md=1", "B/b.md=2"], &old, &old),
            [
                Step::MoveThere(path("A/a.md"), path("B/a.md")),
                Step::TrashThere(path("A"))
            ]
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
            placed(&files, "root").there,
            there(&[
                "1:A/",
                "2:A/B/",
                "3:A/B/a.md=1",
                "4:.images/",
                "5:.images/x.png=2"
            ])
        );
    }

    fn place(id: &str, name: &str, from: &str, to: &str) -> Fix {
        let [id, name, from, to] = [id, name, from, to].map(str::to_owned);
        Fix::Place { id, name, from, to }
    }

    /// What `placed` gives, in whatever order Drive lists the files.
    fn placed_any(files: &[Listed]) -> Placed {
        let mut back = files.to_vec();
        back.reverse();
        let placed = placed(files, "r");
        assert_eq!(super::placed(&back, "r"), placed);
        placed
    }

    #[test]
    fn of_files_with_the_same_path_each_gets_a_name() {
        let is = placed_any(&[
            listed("1", "r", "a.md=1"),
            listed("2", "r", "a.md=2"),
            listed("3", "r", "a.md=3"),
            // After the others, and still its own.
            listed("4", "r", "a 2.md=4"),
        ]);
        assert_eq!(
            is.there,
            there(&["1:a.md=1", "4:a 2.md=4", "2:a 3.md=2", "3:a 4.md=3"])
        );
        assert_eq!(
            is.fixes,
            [
                place("2", "a 3.md", "r", "r"),
                place("3", "a 4.md", "r", "r")
            ]
        );
        assert!(is.twins.is_empty());
        // One that is the same as the first is one too many.
        let is = placed_any(&[listed("1", "r", "a.md=1"), listed("2", "r", "a.md=1")]);
        assert_eq!(is.there, there(&["1:a.md=1"]));
        assert_eq!(is.fixes, [Fix::Drop(path("2"), Item::File("1".to_owned()))]);
    }

    #[test]
    fn folders_with_the_same_path_are_one() {
        let is = placed_any(&[
            listed("1", "r", "W/"),
            listed("2", "r", "W/"),
            listed("3", "1", "a.md=1"),
            listed("4", "2", "a.md=2"),
            listed("5", "2", "b.md=3"),
            listed("6", "2", "X/"),
            listed("7", "6", "c.md=4"),
        ]);
        assert_eq!(
            is.there,
            there(&[
                "1:W/",
                "3:W/a.md=1",
                "4:W/a 2.md=2",
                "5:W/b.md=3",
                "6:W/X/",
                "7:W/X/c.md=4"
            ])
        );
        assert_eq!(
            is.fixes,
            [
                place("5", "b.md", "2", "1"),
                place("6", "X", "2", "1"),
                place("4", "a 2.md", "2", "1"),
            ]
        );
        assert_eq!(is.twins, BTreeMap::from([(path("W"), vec![path("2")])]));
    }

    #[test]
    fn a_folder_and_a_note_with_the_same_path_are_both_there() {
        let is = placed_any(&[
            listed("1", "r", "a.md=1"),
            listed("2", "r", "a.md/"),
            listed("3", "2", "b.md=2"),
            listed("4", "r", "c.md/"),
            listed("5", "r", "c.md=3"),
        ]);
        let expected = [
            "1:a.md=1",
            "2:a 2.md/",
            "3:a 2.md/b.md=2",
            "4:c.md/",
            "5:c 2.md=3",
        ];
        assert_eq!(is.there, there(&expected));
        assert_eq!(
            is.fixes,
            [
                place("2", "a 2.md", "r", "r"),
                place("5", "c 2.md", "r", "r")
            ]
        );
    }

    #[test]
    fn a_note_is_like_another_with_half_of_its_words() {
        for (one, other, expected) in [
            ("a b c d", "a b x y", true),
            ("a b c d", "a x y z", false),
            ("a b", "a b c d", true),
            ("a b", "a b c d e", false),
            ("a b c d e", "a b", false),
            ("a\n\nb", " b  a", true),
            ("a b c", "a x y", false),
            ("a b c d e f", "a b c x y z", true),
            ("", "", false),
            ("a", "b", false),
        ] {
            assert_eq!(
                is_like(one.as_bytes(), other.as_bytes()),
                expected,
                "{one}, {other}"
            );
        }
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
                assert_eq!(
                    placed(&[file, inside], "r"),
                    Placed::default(),
                    "{name:?}{kind}"
                );
            }
        }
    }

    #[test]
    fn a_folder_inside_itself_ends() {
        let files = [listed("1", "r", "A/"), listed("r", "1", "B/")];
        assert_eq!(placed(&files, "r").there, there(&["1:A/", "r:A/B/"]));
    }

    #[test]
    fn notes_folders_and_the_images_of_notebook_are_synced() {
        for note in [
            "a.md",
            "A/B/a.MD",
            ".images/a.png",
            ".images/a b.JPEG",
            "é a.md",
        ] {
            assert!(is_synced(note, false), "{note}");
        }
        for other in [
            "a.pdf",
            ".a.md",
            ".git/a.md",
            "A/.b/a.md",
            ".images",
            ".images/.a.png",
            ".images/a.pdf",
            ".images/png",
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
