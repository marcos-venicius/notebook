//! The folder of images: bringing images into it, and cleaning those that no
//! note has any more (FR-84, FR-86 to FR-88).

use std::io;
use std::path::{Path, PathBuf};

use super::desk::Desk;
use super::ports::NoteStore;
use crate::domain::images::{FOLDER, code_of, image_name, mime_of};
use crate::domain::names::note_name;

/// Why no image was brought in.
#[derive(Debug)]
pub enum NotBrought {
    /// What came is not an image that a note shows.
    NotImage,
    /// It could not be read or copied.
    Failed(io::Error),
}

impl From<io::Error> for NotBrought {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

/// The images that no note has.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Unused {
    /// Their names.
    pub names: Vec<String>,
    /// How many bytes they take.
    pub size: usize,
    /// How many more there are that came in less than a week ago, and stay.
    pub recent: usize,
}

/// Why no image was cleaned.
#[derive(Debug)]
pub enum NotCleaned {
    /// This note or folder, by its path from the notes folder, cannot be read,
    /// so what it has is not known.
    Unread(String),
    /// The disk refused it.
    Failed(io::Error),
}

impl<S: NoteStore> Desk<S> {
    /// Copies `images` to the folder of images, and gives the name of each. One
    /// that is there already is not copied again. With one that is no image,
    /// none is copied.
    ///
    /// # Errors
    ///
    /// When one is no image, or the disk refuses it.
    pub fn bring_images(&self, images: &[Vec<u8>]) -> Result<Vec<String>, NotBrought> {
        let mimes = images.iter().map(|bytes| mime_of(bytes));
        let mimes: Option<Vec<_>> = mimes.collect();
        let mimes = mimes.ok_or(NotBrought::NotImage)?;
        let copied = images.iter().zip(mimes).map(|(bytes, mime)| {
            let (time, code) = self.store.mark(bytes);
            if let Some(name) = self.same_image(&code, bytes) {
                return Ok(name);
            }
            let name = image_name(&time, &code, mime);
            let place = self.folder.join(FOLDER).join(&name);
            if self.store.exists(&place) {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
            }
            self.store.write(&place, bytes)?;
            Ok(name)
        });
        copied.collect()
    }

    /// As [`Desk::bring_images`], with the images in `files`.
    ///
    /// # Errors
    ///
    /// As it, and when a file cannot be read.
    pub fn bring_files(&self, files: &[PathBuf]) -> Result<Vec<String>, NotBrought> {
        let images: io::Result<Vec<_>> = files.iter().map(|file| self.store.read(file)).collect();
        self.bring_images(&images?)
    }

    /// The name of the image already there that has `code` and is `bytes`.
    fn same_image(&self, code: &str, bytes: &[u8]) -> Option<String> {
        let folder = self.folder.join(FOLDER);
        let there = self.store.list(&folder).unwrap_or_default();
        let is_same = |name: &String| {
            code_of(name) == Some(code)
                && self
                    .store
                    .read(&folder.join(name))
                    .is_ok_and(|here| here == bytes)
        };
        there.into_iter().map(|listed| listed.name).find(is_same)
    }

    /// The images whose name is in no note of the notes folder, nor in
    /// `texts`, those of the tabs. When the notes are `synced`, those of the
    /// last week stay: a note that has one may not be saved yet on another
    /// computer.
    ///
    /// # Errors
    ///
    /// When a note cannot be read.
    pub fn unused_images(&self, texts: &[String], synced: bool) -> Result<Unused, NotCleaned> {
        let folder = self.folder.join(FOLDER);
        let there = self.store.list(&folder).unwrap_or_default();
        let mut names: Vec<String> = there.into_iter().map(|listed| listed.name).collect();
        names.retain(|name| code_of(name).is_some());
        names.retain(|name| !texts.iter().any(|text| text.contains(name)));
        self.drop_used(&self.folder, &mut Vec::new(), &mut names)?;
        let found = names.len();
        if synced {
            // They start with when they came in.
            let week_ago = self.store.week_ago();
            names.retain(|name| name.split('-').next() < Some(&week_ago));
        }
        let recent = found - names.len();
        let sizes = names.iter().map(|name| self.store.read(&folder.join(name)));
        let size = sizes.flatten().map(|bytes| bytes.len()).sum();
        Ok(Unused {
            names,
            size,
            recent,
        })
    }

    /// Sends [`Desk::unused_images`] to the trash, and says how many went.
    ///
    /// # Errors
    ///
    /// As it, and when the disk refuses it; those before then stay there.
    pub fn clean_images(&self, texts: &[String], synced: bool) -> Result<usize, NotCleaned> {
        let unused = self.unused_images(texts, synced)?;
        for name in &unused.names {
            let place = self.folder.join(FOLDER).join(name);
            self.store.trash(&place).map_err(NotCleaned::Failed)?;
        }
        Ok(unused.names.len())
    }

    /// Takes out of `names` those in a note of `folder`, hidden ones too,
    /// inside the folders `above`.
    fn drop_used(
        &self,
        folder: &Path,
        above: &mut Vec<PathBuf>,
        names: &mut Vec<String>,
    ) -> Result<(), NotCleaned> {
        let real = self.store.real(folder);
        // A link to a folder it is in would go on for ever.
        if above.contains(&real) {
            return Ok(());
        }
        above.push(real);
        let unread = |place: &Path| {
            let path = place.strip_prefix(&self.folder).unwrap_or(place);
            NotCleaned::Unread(path.to_string_lossy().into_owned())
        };
        for listed in self.store.list(folder).map_err(|_| unread(folder))? {
            let place = folder.join(&listed.name);
            if listed.folder {
                self.drop_used(&place, above, names)?;
            } else if note_name(&listed.name).is_some() {
                let bytes = self.store.read(&place).map_err(|_| unread(&place))?;
                // Whatever is not text around it, a name is.
                let text = String::from_utf8_lossy(&bytes);
                names.retain(|name| !text.contains(name.as_str()));
            }
        }
        above.pop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::test_support::Memory;

    const GIF: &[u8] = b"GIF89a one";
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n two";

    fn desk(store: &Memory) -> Desk<&Memory> {
        store.create_folder_at("/n");
        Desk::new(store, "/n".into(), "Untitled".to_owned())
    }

    fn at(name: &str) -> String {
        format!("/n/{FOLDER}/{name}")
    }

    #[test]
    fn an_image_is_copied_once() {
        let store = Memory::default();
        let desk = desk(&store);
        let names = desk.bring_images(&[GIF.to_vec(), PNG.to_vec()]).unwrap();
        let kinds = names.iter().map(|name| name.rsplit('.').next().unwrap());
        assert!(kinds.eq(["gif", "png"]));
        assert_eq!(store.get(&at(&names[0])).unwrap(), GIF);
        assert_eq!(store.get(&at(&names[1])).unwrap(), PNG);
        store.put("/x/a.txt", PNG);
        let again = desk.bring_files(&["/x/a.txt".into()]).unwrap();
        assert_eq!(again, names[1..], "with its first date");
    }

    #[test]
    fn only_the_very_same_image_is_taken_for_it() {
        let store = Memory::default();
        let desk = desk(&store);
        let (_, code) = (&store).mark(GIF);
        let other = at(&image_name("20200101T000000Z", &code, "image/gif"));
        store.put(&other, b"GIF89a other");
        let names = desk.bring_images(&[GIF.to_vec()]).unwrap();
        assert_ne!(at(&names[0]), other);
        assert_eq!(store.get(&at(&names[0])).unwrap(), GIF);
    }

    #[test]
    fn an_image_never_takes_the_place_of_another() {
        let store = Memory::default();
        let desk = desk(&store);
        let (_, code) = (&store).mark(GIF);
        let name = at(&image_name(&store.next_time(), &code, "image/gif"));
        store.put(&name, b"other");
        let refused = desk.bring_images(&[GIF.to_vec()]);
        assert!(matches!(refused, Err(NotBrought::Failed(_))));
        assert_eq!(store.get(&name).unwrap(), b"other");
    }

    #[test]
    fn what_is_no_image_is_not_copied() {
        let store = Memory::with("/x/a.png", b"text");
        let desk = desk(&store);
        let refused = desk.bring_images(&[GIF.to_vec(), b"text".to_vec()]);
        assert!(matches!(refused, Err(NotBrought::NotImage)));
        let refused = desk.bring_files(&["/x/a.png".into()]);
        assert!(matches!(refused, Err(NotBrought::NotImage)));
        let refused = desk.bring_files(&["/x/none.png".into()]);
        assert!(matches!(refused, Err(NotBrought::Failed(_))));
        assert!(!(&store).is_folder(Path::new("/n/.images")));
    }

    #[test]
    fn only_images_that_no_note_has_are_cleaned() {
        let store = Memory::default();
        let desk = desk(&store);
        assert_eq!(desk.unused_images(&[], true).unwrap(), Unused::default());
        let name = |n: u8| format!("20261228T14320{n}Z-3fa94c1b.png");
        for n in 0..6 {
            store.put(&at(&name(n)), &[0; 10]);
        }
        store.put(&at("mine.png"), b"");
        store.put("/n/a.md", format!("![](.images/{})", name(0)).as_bytes());
        let text = [b"\xff ", name(1).as_bytes()].concat();
        store.put("/n/b/c.md", &text);
        store.put("/n/.d/.e.md", name(2).as_bytes());
        store.put("/n/f.txt", name(3).as_bytes());
        store.link("/n/b/loop", "/n");
        let texts = [format!("![](notebook://{})", name(4))];
        let names = vec![name(3), name(5)];
        let unused = desk.unused_images(&texts, false).unwrap();
        assert_eq!(
            unused,
            Unused {
                names,
                size: 20,
                recent: 0
            }
        );
        assert_eq!(store.trashed(), [""; 0], "looking changes nothing");
        assert_eq!(desk.clean_images(&texts, false).unwrap(), 2);
        assert_eq!(store.trashed(), [at(&name(3)), at(&name(5))]);
    }

    #[test]
    fn synced_images_of_the_last_week_stay() {
        let store = Memory::default();
        let desk = desk(&store);
        let name = |n: u8| format!("20261221T14320{n}Z-3fa94c1b.png");
        for n in 1..=4 {
            store.put(&at(&name(n)), &[0; 10]);
        }
        store.put("/n/a.md", name(4).as_bytes());
        // Those of a week ago to the second are of the last week still.
        let expected = Unused {
            names: vec![name(1), name(2)],
            size: 20,
            recent: 1,
        };
        assert_eq!(desk.unused_images(&[], true).unwrap(), expected);
        assert_eq!(desk.clean_images(&[], true).unwrap(), 2);
        assert_eq!(store.trashed(), [at(&name(1)), at(&name(2))]);
        assert_eq!(desk.clean_images(&[], false).unwrap(), 1);
    }

    #[test]
    fn nothing_is_cleaned_when_a_note_cannot_be_read() {
        let store = Memory::default();
        let desk = desk(&store);
        store.put(&at("20261228T143205Z-3fa94c1b.png"), b"");
        store.put("/n/b/c.md", b"");
        store.refuse(true);
        let refused = desk.clean_images(&[], false);
        assert!(matches!(refused, Err(NotCleaned::Unread(path)) if path == "b/c.md"));
        assert_eq!(store.trashed(), [""; 0]);
        let refused = Desk::new(&store, "/none".into(), String::new()).clean_images(&[], false);
        assert!(matches!(refused, Ok(0)));
    }
}
