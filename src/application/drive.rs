//! What Notebook asks of Google Drive (FR-77). It only sees the files it made,
//! as the access it has is `drive.file`.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, json};

use super::cloud::Secret;
use super::ports::{Method, Request, Web};
use crate::domain::sign_in::form;
use crate::domain::sync::{Item, Listed};

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOADS: &str = "https://www.googleapis.com/upload/drive/v3/files";

const FOLDER: &str = "application/vnd.google-apps.folder";
const JSON: &str = "application/json; charset=UTF-8";

/// The name of the folder of the notes, which the user may change.
const ROOT: &str = "Notebook";

/// What tells the folder of the notes from any other, whatever its name.
const MARK: (&str, &str) = ("notebook", "root");

/// What tells that a note is private (FR-82). Drive shows it to no one, nor to
/// another app.
const PRIVATE: (&str, &str) = ("private", "yes");

/// Why something could not be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// There is no connection, which this says.
    Offline(String),
    /// The user has to sign in again.
    SignedOut,
    /// Drive is to be asked again later.
    Busy,
    /// Drive has no more room for it.
    Full,
    /// Anything else, which this says.
    Failed(String),
}

/// All that Notebook has in Drive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The ID of the folder of the notes; none before the first is sent.
    pub root: Option<String>,
    /// Every file and folder.
    pub files: Vec<Listed>,
    /// The IDs of the notes that are private.
    pub private: BTreeSet<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    next_page_token: Option<String>,
    #[serde(default)]
    incomplete_search: bool,
    #[serde(default)]
    files: Vec<Entry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Entry {
    id: String,
    name: String,
    mime_type: String,
    parents: Vec<String>,
    /// The only one that Drive always has: after its website changes a file, it
    /// gives no SHA-256 of it.
    md5_checksum: String,
    app_properties: Value,
    trashed: bool,
    head_revision_id: String,
}

/// What was in a file, each time.
#[derive(Debug, Deserialize)]
struct Revisions {
    #[serde(default)]
    revisions: Vec<Entry>,
}

/// Google Drive, with the access to the user's account.
#[derive(Debug, Clone, Copy)]
pub struct Drive<'a, W> {
    /// The internet.
    pub web: &'a W,
    /// The access.
    pub access: &'a Secret,
}

impl<W: Web> Drive<'_, W> {
    /// Everything there, but for what is in the trash.
    ///
    /// # Errors
    ///
    /// When any part of it does not come: what is missing would be taken as
    /// deleted.
    pub fn list(&self) -> Result<Listing, Trouble> {
        let mut entries = Vec::new();
        let mut next = String::new();
        loop {
            let query = form(&[
                ("q", "trashed=false"),
                ("spaces", "drive"),
                ("pageSize", "1000"),
                (
                    "fields",
                    "nextPageToken,incompleteSearch,files(id,name,mimeType,parents,md5Checksum,appProperties)",
                ),
                ("pageToken", &next),
            ]);
            let query = query.trim_end_matches("&pageToken=");
            let page: Page = self.ask(Method::Get, &format!("{FILES}?{query}"), None)?;
            if page.incomplete_search {
                return Err(Trouble::Busy);
            }
            entries.extend(page.files);
            match page.next_page_token {
                Some(token) => next = token,
                None => break,
            }
        }
        // Two computers may have made one each: all then take the same.
        let marked = entries
            .iter()
            .filter(|it| it.app_properties[MARK.0] == MARK.1);
        let root = marked.map(|it| it.id.clone()).min();
        let private = entries
            .iter()
            .filter(|it| it.app_properties[PRIVATE.0] == PRIVATE.1);
        let private = private.map(|it| it.id.clone()).collect();
        let files = entries.into_iter().map(|it| Listed {
            item: if it.mime_type == FOLDER {
                Item::Folder
            } else {
                Item::File(it.md5_checksum)
            },
            parent: it.parents.into_iter().next().unwrap_or_default(),
            id: it.id,
            name: it.name,
        });
        Ok(Listing {
            root,
            files: files.collect(),
            private,
        })
    }

    /// The code of what is in the file `id`; none when it is in the trash or
    /// nowhere.
    ///
    /// # Errors
    ///
    /// When Drive does not say.
    pub fn look(&self, id: &str) -> Result<Option<Item>, Trouble> {
        let address = format!("{FILES}/{id}?fields=trashed,mimeType,md5Checksum");
        let (status, body) = self.send(Method::Get, &address, None)?;
        if status == 404 {
            return Ok(None);
        }
        let entry: Entry = read(status, &body)?;
        let item = if entry.mime_type == FOLDER {
            Item::Folder
        } else {
            Item::File(entry.md5_checksum)
        };
        Ok((!entry.trashed).then_some(item))
    }

    /// Makes the folder of the notes, and gives its ID.
    ///
    /// # Errors
    ///
    /// When it is not made.
    pub fn make_root(&self) -> Result<String, Trouble> {
        let about = json!({"name": ROOT, "mimeType": FOLDER, "appProperties": {MARK.0: MARK.1}});
        self.make(&about)
    }

    /// Makes a folder in another, and gives its ID.
    ///
    /// # Errors
    ///
    /// When it is not made.
    pub fn make_folder(&self, name: &str, parent: &str) -> Result<String, Trouble> {
        self.make(&json!({"name": name, "mimeType": FOLDER, "parents": [parent]}))
    }

    fn make(&self, about: &Value) -> Result<String, Trouble> {
        let sent = about.to_string();
        let address = format!("{FILES}?fields=id");
        let entry: Entry = self.ask(Method::Post, &address, Some((JSON, sent.as_bytes())))?;
        Ok(entry.id)
    }

    /// Puts a new file in a folder, already marked when it is `private`, and
    /// gives its ID; none when the folder is in the trash, and so is the file.
    ///
    /// # Errors
    ///
    /// When it is not put there.
    pub fn create(
        &self,
        name: &str,
        parent: &str,
        bytes: &[u8],
        private: bool,
    ) -> Result<Option<String>, Trouble> {
        let mut about = json!({"name": name, "parents": [parent]});
        if private {
            about["appProperties"] = json!({PRIVATE.0: PRIVATE.1});
        }
        // Between the parts, a line that is in none of them.
        let mut mark = "notebook".to_owned();
        while bytes
            .windows(mark.len())
            .any(|part| part == mark.as_bytes())
        {
            mark.push('-');
            mark.push_str(&bytes.len().to_string());
        }
        let kind = kind_of(name);
        let mut sent = format!(
            "--{mark}\r\nContent-Type: {JSON}\r\n\r\n{about}\r\n--{mark}\r\nContent-Type: {kind}\r\n\r\n"
        )
        .into_bytes();
        sent.extend(bytes);
        sent.extend(format!("\r\n--{mark}--\r\n").into_bytes());
        let address = format!("{UPLOADS}?uploadType=multipart&fields=id,trashed");
        let kind = format!("multipart/related; boundary={mark}");
        let entry: Entry = self.ask(Method::Post, &address, Some((&kind, &sent)))?;
        Ok((!entry.trashed).then_some(entry.id))
    }

    /// Puts `bytes` in place of what is in the file `id`, called `name`, and
    /// gives the ID that Drive gives to this version of it; none when the file
    /// is in the trash.
    ///
    /// # Errors
    ///
    /// When they are not put there; the file is then as it was.
    pub fn update(&self, id: &str, name: &str, bytes: &[u8]) -> Result<Option<String>, Trouble> {
        let address = format!("{UPLOADS}/{id}?uploadType=media&fields=headRevisionId,trashed");
        let entry: Entry = self.ask(Method::Patch, &address, Some((kind_of(name), bytes)))?;
        Ok((!entry.trashed).then_some(entry.head_revision_id))
    }

    /// What was in the file `id` right before `ours` was put there, when it is
    /// not `known`: someone put it there meanwhile, and it was written over.
    ///
    /// # Errors
    ///
    /// When Drive does not say.
    pub fn lost(&self, id: &str, ours: &str, known: &Item) -> Result<Option<Vec<u8>>, Trouble> {
        let address =
            format!("{FILES}/{id}/revisions?pageSize=1000&fields=revisions(id,md5Checksum)");
        let Revisions { revisions } = self.ask(Method::Get, &address, None)?;
        // The oldest is first.
        let place = revisions.iter().position(|it| it.id == ours);
        let before = place.and_then(|place| revisions[..place].last());
        let Some(before) = before.filter(|it| Item::File(it.md5_checksum.clone()) != *known) else {
            return Ok(None);
        };
        let address = format!("{FILES}/{id}/revisions/{}?alt=media", before.id);
        self.bytes(&address).map(Some)
    }

    /// Whether the note `id` is marked as private now.
    ///
    /// # Errors
    ///
    /// When Drive does not say.
    pub fn is_private(&self, id: &str) -> Result<bool, Trouble> {
        let address = format!("{FILES}/{id}?fields=appProperties");
        let entry: Entry = self.ask(Method::Get, &address, None)?;
        Ok(entry.app_properties[PRIVATE.0] == PRIVATE.1)
    }

    /// What is in the file `id`.
    ///
    /// # Errors
    ///
    /// When it does not come.
    pub fn fetch(&self, id: &str) -> Result<Vec<u8>, Trouble> {
        self.bytes(&format!("{FILES}/{id}?alt=media"))
    }

    fn bytes(&self, address: &str) -> Result<Vec<u8>, Trouble> {
        let (status, body) = self.send(Method::Get, address, None)?;
        if status == 200 {
            Ok(body)
        } else {
            Err(trouble(status, &body))
        }
    }

    /// Calls what is at `id` by `name`, and moves it from the folder `from` to
    /// the folder `to`.
    ///
    /// # Errors
    ///
    /// When it is not moved.
    pub fn move_to(&self, id: &str, name: &str, from: &str, to: &str) -> Result<(), Trouble> {
        let mut address = format!("{FILES}/{id}?fields=id");
        if from != to {
            address = format!("{address}&addParents={to}&removeParents={from}");
        }
        self.change(&address, &json!({"name": name})).map(drop)
    }

    /// Marks the note `id` as private, or takes the mark away.
    ///
    /// # Errors
    ///
    /// When Drive does not take it.
    pub fn mark(&self, id: &str, private: bool) -> Result<(), Trouble> {
        let mark = private.then_some(PRIVATE.1);
        let address = format!("{FILES}/{id}?fields=id");
        self.change(&address, &json!({"appProperties": {PRIVATE.0: mark}}))
            .map(drop)
    }

    /// Sends what is at `id`, which was `known`, to the trash of Drive. It
    /// comes back when someone changed it right before.
    ///
    /// # Errors
    ///
    /// When it does not go.
    pub fn trash(&self, id: &str, known: &Item) -> Result<(), Trouble> {
        let address = format!("{FILES}/{id}?fields=md5Checksum");
        let entry = self.change(&address, &json!({"trashed": true}))?;
        if matches!(known, Item::File(sum) if *sum != entry.md5_checksum) {
            self.change(&address, &json!({"trashed": false}))?;
        }
        Ok(())
    }

    fn change(&self, address: &str, to: &Value) -> Result<Entry, Trouble> {
        let sent = to.to_string();
        self.ask(Method::Patch, address, Some((JSON, sent.as_bytes())))
    }

    fn ask<T: for<'a> Deserialize<'a>>(
        &self,
        method: Method,
        address: &str,
        body: Option<(&str, &[u8])>,
    ) -> Result<T, Trouble> {
        let (status, body) = self.send(method, address, body)?;
        read(status, &body)
    }

    fn send(
        &self,
        method: Method,
        address: &str,
        body: Option<(&str, &[u8])>,
    ) -> Result<(u16, Vec<u8>), Trouble> {
        let request = Request {
            method,
            address,
            access: Some(self.access),
            body,
        };
        let answer = self.web.send(&request).map_err(Trouble::Offline)?;
        Ok((answer.status, answer.body))
    }
}

fn read<T: for<'a> Deserialize<'a>>(status: u16, body: &[u8]) -> Result<T, Trouble> {
    if status != 200 {
        return Err(trouble(status, body));
    }
    serde_json::from_slice(body).map_err(|error| Trouble::Failed(error.to_string()))
}

/// What an answer that is not the one asked for means.
fn trouble(status: u16, body: &[u8]) -> Trouble {
    let said: Value = serde_json::from_slice(body).unwrap_or_default();
    let reason = said["error"]["errors"][0]["reason"]
        .as_str()
        .unwrap_or_default();
    match (status, reason) {
        (401, _) => Trouble::SignedOut,
        (403, "storageQuotaExceeded") => Trouble::Full,
        (403, "rateLimitExceeded" | "userRateLimitExceeded") | (429 | 500..=599, _) => {
            Trouble::Busy
        }
        _ => Trouble::Failed(format!("HTTP {status} {reason}").trim_end().to_owned()),
    }
}

/// What kind of file one called `name` is.
fn kind_of(name: &str) -> &'static str {
    let extension = name.rsplit('.').next().unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "md" => "text/markdown",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::Answer;
    use crate::application::test_drive::{FakeDrive, error};

    /// A web that always gives this answer.
    struct Always(u16, &'static str);

    impl Web for Always {
        fn send(&self, _: &Request) -> Result<Answer, String> {
            Ok(Answer {
                status: self.0,
                body: self.1.as_bytes().to_vec(),
            })
        }
    }

    fn with<T>(web: &impl Web, act: impl FnOnce(Drive<'_, &dyn Web>) -> T) -> T {
        let access = Secret("key".to_owned());
        let web: &dyn Web = web;
        act(Drive {
            web: &web,
            access: &access,
        })
    }

    #[test]
    fn each_refusal_says_what_can_be_done() {
        for (status, reason, means) in [
            (401, "authError", Trouble::SignedOut),
            (403, "storageQuotaExceeded", Trouble::Full),
            (403, "rateLimitExceeded", Trouble::Busy),
            (403, "userRateLimitExceeded", Trouble::Busy),
            (429, "", Trouble::Busy),
            (500, "backendError", Trouble::Busy),
            (599, "", Trouble::Busy),
            (403, "other", Trouble::Failed("HTTP 403 other".to_owned())),
            (404, "", Trouble::Failed("HTTP 404".to_owned())),
        ] {
            assert_eq!(trouble(status, &error(status, reason).body), means);
        }
        let plain = trouble(400, b"<html>");
        assert_eq!(plain, Trouble::Failed("HTTP 400".to_owned()));
    }

    #[test]
    fn what_comes_wrong_is_not_taken() {
        let is_failed = |it: Trouble| matches!(it, Trouble::Failed(_));
        assert!(with(&Always(200, "{"), |it| is_failed(
            it.list().unwrap_err()
        )));
        // Not everything was looked at.
        let partial = Always(200, r#"{"incompleteSearch":true,"files":[]}"#);
        assert_eq!(with(&partial, |it| it.list()), Err(Trouble::Busy));
        assert_eq!(
            with(&Always(500, "a"), |it| it.fetch("1")),
            Err(Trouble::Busy)
        );
        assert_eq!(
            with(&Always(500, "a"), |it| it.look("1")),
            Err(Trouble::Busy)
        );
        assert_eq!(with(&Always(404, "a"), |it| it.look("1")), Ok(None));
    }

    #[test]
    fn a_file_that_has_the_mark_between_the_parts_arrives_whole() {
        let drive = FakeDrive::default();
        let text = b"\r\n--notebook--\r\n--notebook\r\nnotebook-31";
        with(&drive, |it| {
            let root = it.make_root().unwrap();
            it.create("a.md", &root, text, false).unwrap();
        });
        assert_eq!(drive.files.borrow()[1].bytes, text);
        // The mark does not grow with the file.
        let long = [b'a'; 500];
        with(&drive, |it| it.create("b.md", "id001", &long, false)).unwrap();
        assert_eq!(drive.files.borrow()[2].bytes, long);
    }

    #[test]
    fn every_computer_takes_the_same_folder_of_two() {
        let drive = FakeDrive::default();
        let root = with(&drive, |it| {
            it.make_folder("Notebook", "mine").unwrap();
            it.make_root().unwrap();
            it.make_root().unwrap();
            it.list().unwrap().root
        });
        assert_eq!(root.as_deref(), Some("id002"));
    }

    #[test]
    fn a_new_name_alone_does_not_change_the_folder() {
        let drive = FakeDrive::default();
        with(&drive, |it| it.move_to("1", "b.md", "2", "2")).ok();
        with(&drive, |it| it.move_to("1", "b.md", "2", "3")).ok();
        let place = "Patch drive/v3/files/1?fields=id";
        let expected = [
            place.to_owned(),
            format!("{place}&addParents=3&removeParents=2"),
        ];
        assert_eq!(*drive.asked.borrow(), expected);
    }

    #[test]
    fn each_file_says_what_it_is() {
        for (name, kind) in [
            ("a.md", "text/markdown"),
            ("a.b.PNG", "image/png"),
            ("a.jpg", "image/jpeg"),
            ("a.jpeg", "image/jpeg"),
            ("a.gif", "image/gif"),
            ("a.webp", "image/webp"),
            ("a.svg", "image/svg+xml"),
            ("a.bin", "application/octet-stream"),
        ] {
            assert_eq!(kind_of(name), kind);
        }
    }
}
