//! Where things are: paths as the user writes them, as the page knows them and
//! as links say them. Only their text; nothing here looks at the disk.

use std::path::{Component, Path, PathBuf};

/// The path the user wrote, where `~` is the folder `home`. None when it does
/// not say the whole way.
#[must_use]
pub fn expanded(typed: &str, home: &Path) -> Option<PathBuf> {
    let typed = Path::new(typed.trim());
    let path = match typed.strip_prefix("~") {
        Ok(rest) => home.join(rest),
        Err(_) => typed.to_owned(),
    };
    // Its parts put together again, which drops a `/` at the end.
    path.is_absolute().then(|| path.components().collect())
}

/// `path` as the user would write it, with `~` for the folder `home`.
#[must_use]
pub fn shortened(path: &Path, home: &Path) -> String {
    let short = match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => PathBuf::from("~"),
        Ok(rest) => Path::new("~").join(rest),
        Err(_) => path.to_owned(),
    };
    short.to_string_lossy().into_owned()
}

/// Where `path`, relative and going down only, leads from `root`; `root`
/// itself when it is empty. None when it would lead anywhere else.
#[must_use]
pub fn within(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let down = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    down.then(|| root.components().chain(path.components()).collect())
}

/// The way from `root` to `path`, or none when it is not inside it.
#[must_use]
pub fn relative(root: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    Some(rest.to_string_lossy().into_owned())
}

/// Where `path` is once `from` is moved to `to`; none when it does not move
/// with it.
#[must_use]
pub fn moved(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(to.components().chain(rest.components()).collect())
}

/// Where the link `path` leads, from a note in `folder`. None when it leaves
/// `root`, the notes folder.
#[must_use]
pub fn linked(root: &Path, folder: &Path, path: &str) -> Option<PathBuf> {
    let mut place = folder.to_owned();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) => place.push(name),
            Component::CurDir => {}
            Component::ParentDir => {
                place.pop();
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    place.starts_with(root).then_some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> &'static Path {
        Path::new("/home/ana")
    }

    #[test]
    fn a_path_as_the_user_writes_it() {
        let expanded = |typed| expanded(typed, home()).map(|path| path.display().to_string());
        assert_eq!(expanded(" ~/Notas ").as_deref(), Some("/home/ana/Notas"));
        assert_eq!(expanded("~").as_deref(), Some("/home/ana"));
        assert_eq!(expanded("/data/notes/").as_deref(), Some("/data/notes"));
        for typed in ["", "Notas", "./a", "~ana/x"] {
            assert_eq!(expanded(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_path_as_the_user_reads_it() {
        let shortened = |path: &str| shortened(Path::new(path), home());
        assert_eq!(shortened("/home/ana/Notas"), "~/Notas");
        assert_eq!(shortened("/home/ana"), "~");
        assert_eq!(shortened("/home/anabela/x"), "/home/anabela/x");
    }

    #[test]
    fn only_down_from_the_root() {
        let within = |path| within(Path::new("/n"), path);
        assert_eq!(within("a/b.md"), Some("/n/a/b.md".into()));
        assert_eq!(within("").unwrap().as_os_str(), "/n");
        for path in ["..", "a/../../b", "/etc/passwd", "./a"] {
            assert_eq!(within(path), None, "{path}");
        }
    }

    #[test]
    fn the_way_from_the_root() {
        let relative = |path: &str| relative(Path::new("/n"), Path::new(path));
        assert_eq!(relative("/n/a/b.md").as_deref(), Some("a/b.md"));
        assert_eq!(relative("/n").as_deref(), Some(""));
        assert_eq!(relative("/nn/a"), None);
    }

    #[test]
    fn what_is_inside_moves_along() {
        let moved = |path: &str| moved(Path::new(path), Path::new("/n/a"), Path::new("/n/c/a"));
        assert_eq!(moved("/n/a/b.md"), Some("/n/c/a/b.md".into()));
        assert_eq!(moved("/n/a").unwrap().as_os_str(), "/n/c/a");
        assert_eq!(moved("/n/ab"), None);
    }

    #[test]
    fn links_stay_in_the_notes_folder() {
        let linked = |path| linked(Path::new("/n"), Path::new("/n/a"), path);
        assert_eq!(linked("b.md"), Some("/n/a/b.md".into()));
        assert_eq!(linked("./b/c.md"), Some("/n/a/b/c.md".into()));
        assert_eq!(linked("../d.md"), Some("/n/d.md".into()));
        for path in ["../../x.md", "/n/a/b.md", "../../../../etc/x.md"] {
            assert_eq!(linked(path), None, "{path}");
        }
    }
}
