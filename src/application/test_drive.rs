//! A Google Drive in memory, which answers as the real one does.

use std::cell::{Cell, RefCell};

use serde_json::{Value, json};

use super::ports::{Answer, Method, Request, Web};

const FOLDER: &str = "application/vnd.google-apps.folder";

/// What is in a file, for the tests, where its MD5 would be.
#[must_use]
pub fn sum(bytes: &[u8]) -> String {
    format!("#{}", String::from_utf8_lossy(bytes))
}

#[derive(Debug, Clone, Default)]
pub struct Stored {
    pub id: String,
    pub name: String,
    pub parent: String,
    pub kind: String,
    pub bytes: Vec<u8>,
    pub mark: Value,
    /// Whether it is marked as private.
    pub private: bool,
    pub trashed: bool,
    /// Whether it went to the trash with the folder it was in.
    pub swept: bool,
    /// What it had each time that something was put in it, with an ID.
    pub revisions: Vec<(String, Vec<u8>)>,
}

type Meanwhile = (String, Box<dyn FnOnce(&FakeDrive)>);

#[derive(Default)]
pub struct FakeDrive {
    pub files: RefCell<Vec<Stored>>,
    /// Each request: the method and what comes after the host.
    pub asked: RefCell<Vec<String>>,
    /// What is answered instead, once this many more requests were.
    pub refuses: RefCell<Option<(usize, Result<Answer, String>)>>,
    /// Whether that is answered only once.
    pub once: RefCell<bool>,
    /// Something done right before the first request that has this in it.
    pub meanwhile: RefCell<Option<Meanwhile>>,
    /// How many files a page has; all of them when it is 0.
    pub page: Cell<usize>,
}

fn ok(value: &Value) -> Answer {
    Answer {
        status: 200,
        body: value.to_string().into_bytes(),
    }
}

/// An error, as Google words it.
#[must_use]
pub fn error(status: u16, reason: &str) -> Answer {
    let body = json!({"error": {"code": status, "errors": [{"reason": reason}]}});
    Answer {
        status,
        body: body.to_string().into_bytes(),
    }
}

impl std::fmt::Debug for FakeDrive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.tree().fmt(f)
    }
}

impl FakeDrive {
    /// What is in the folder of the notes, by path, with what each file has.
    pub fn tree(&self) -> Vec<String> {
        let files = self.files.borrow();
        let root = files.iter().find(|it| it.mark == "root" && !it.trashed);
        let mut paths = Vec::new();
        let mut folders: Vec<(String, String)> = root
            .map(|it| (it.id.clone(), String::new()))
            .into_iter()
            .collect();
        while let Some((id, way)) = folders.pop() {
            for file in files.iter().filter(|it| it.parent == id && !it.trashed) {
                let path = format!("{way}{}", file.name);
                if file.kind == FOLDER {
                    folders.push((file.id.clone(), format!("{path}/")));
                    paths.push(format!("{path}/"));
                } else {
                    paths.push(format!("{path}={}", String::from_utf8_lossy(&file.bytes)));
                }
            }
        }
        paths.sort();
        paths
    }

    /// Changes the file called `name`.
    ///
    /// # Panics
    ///
    /// When there is none.
    pub fn change(&self, name: &str, change: impl FnOnce(&mut Stored)) {
        let mut files = self.files.borrow_mut();
        change(
            files
                .iter_mut()
                .find(|it| it.name == name && !it.trashed)
                .unwrap(),
        );
    }

    /// The names of the notes marked as private.
    pub fn private(&self) -> Vec<String> {
        let files = self.files.borrow();
        let private = files.iter().filter(|it| it.private && !it.trashed);
        private.map(|it| it.name.clone()).collect()
    }

    /// The names of what is in the trash.
    pub fn trashed(&self) -> Vec<String> {
        let files = self.files.borrow();
        let trashed = files.iter().filter(|it| it.trashed);
        trashed.map(|it| it.name.clone()).collect()
    }

    fn add(&self, about: &Value, kind: &str, bytes: &[u8]) -> Answer {
        let mut files = self.files.borrow_mut();
        let id = format!("id{:03}", files.len() + 1);
        let parent = about["parents"][0].as_str().unwrap_or("mine");
        // What is put in a folder of the trash is there too.
        let trashed = files.iter().any(|it| it.id == parent && it.trashed);
        files.push(Stored {
            id: id.clone(),
            name: about["name"].as_str().unwrap().to_owned(),
            parent: parent.to_owned(),
            kind: about["mimeType"].as_str().unwrap_or(kind).to_owned(),
            bytes: bytes.to_vec(),
            mark: about["appProperties"]["notebook"].clone(),
            private: about["appProperties"]["private"] == "yes",
            trashed,
            swept: false,
            revisions: Vec::new(),
        });
        ok(&json!({"id": id, "trashed": trashed}))
    }

    fn list(&self, query: &str) -> Answer {
        assert!(query.contains("q=trashed%3Dfalse&spaces=drive&pageSize=1000&fields="));
        let files = self.files.borrow();
        let files: Vec<&Stored> = files.iter().filter(|it| !it.trashed).collect();
        let from = query.split_once("&pageToken=");
        let from = from.map_or(0, |(_, token)| token.parse::<usize>().unwrap());
        let to = match self.page.get() {
            0 => files.len(),
            page => files.len().min(from + page),
        };
        let entry = |it: &&Stored| {
            let mut entry = json!({
                "id": it.id, "name": it.name, "mimeType": it.kind, "parents": [it.parent],
            });
            if it.kind != FOLDER {
                entry["md5Checksum"] = json!(sum(&it.bytes));
            }
            if !it.mark.is_null() {
                entry["appProperties"] = json!({"notebook": it.mark});
            } else if it.private {
                entry["appProperties"] = json!({"private": "yes"});
            }
            entry
        };
        let mut page = json!({"files": files[from..to].iter().map(entry).collect::<Vec<_>>()});
        if to < files.len() {
            page["nextPageToken"] = json!(to.to_string());
        }
        ok(&page)
    }

    fn patch(&self, id: &str, query: &str, kind: &str, body: &[u8]) -> Answer {
        let mut files = self.files.borrow_mut();
        let Some(file) = files.iter_mut().find(|it| it.id == id) else {
            return error(404, "notFound");
        };
        if query.starts_with("uploadType=media") {
            kind.clone_into(&mut file.kind);
            // What a test did to it by itself is one too.
            for bytes in [file.bytes.clone(), body.to_vec()] {
                let id = format!("r{}", file.revisions.len());
                file.revisions.push((id, bytes));
            }
            file.bytes = body.to_vec();
            let last = &file.revisions.last().unwrap().0;
            return ok(&json!({"headRevisionId": last, "trashed": file.trashed}));
        }
        let to: Value = serde_json::from_slice(body).unwrap();
        if let Some(name) = to["name"].as_str() {
            name.clone_into(&mut file.name);
        }
        // Null takes it away, and what is not said stays.
        if let Some(private) = to["appProperties"].get("private") {
            file.private = private == "yes";
        }
        if let Some((_, parents)) = query.split_once("&addParents=") {
            let (new, old) = parents.split_once("&removeParents=").unwrap();
            if file.parent != old {
                return error(400, "parentNotAParent");
            }
            new.clone_into(&mut file.parent);
        }
        if to["trashed"] == true {
            let mut gone = vec![id.to_owned()];
            while let Some(gone_id) = gone.pop() {
                let it = |file: &&mut Stored| file.id == gone_id || file.parent == gone_id;
                for file in files.iter_mut().filter(it) {
                    if !file.trashed {
                        file.trashed = true;
                        file.swept = file.id != id;
                        gone.push(file.id.clone());
                    }
                }
            }
        }
        let file = files.iter_mut().find(|it| it.id == id).unwrap();
        if to["trashed"] == false {
            file.trashed = false;
        }
        ok(&json!({"id": id, "md5Checksum": sum(&file.bytes)}))
    }

    fn get(&self, id: &str, query: &str) -> Answer {
        let files = self.files.borrow();
        let (id, revision) = id.split_once("/revisions").unwrap_or((id, "none"));
        let Some(file) = files.iter().find(|it| it.id == id) else {
            return error(404, "notFound");
        };
        if revision.is_empty() {
            let entry =
                |(id, bytes): &(String, Vec<u8>)| json!({"id": id, "md5Checksum": sum(bytes)});
            let all: Vec<Value> = file.revisions.iter().map(entry).collect();
            return ok(&json!({"revisions": all}));
        }
        if let Some(id) = revision.strip_prefix('/') {
            assert_eq!(query, "alt=media");
            let (_, bytes) = file.revisions.iter().find(|it| it.0 == id).unwrap();
            return Answer {
                status: 200,
                body: bytes.clone(),
            };
        }
        if query == "alt=media" {
            return Answer {
                status: 200,
                body: file.bytes.clone(),
            };
        }
        let mut about = json!({"trashed": file.trashed, "mimeType": file.kind});
        if file.kind != FOLDER {
            about["md5Checksum"] = json!(sum(&file.bytes));
        }
        if file.private {
            about["appProperties"] = json!({"private": "yes"});
        }
        ok(&about)
    }
}

impl Web for FakeDrive {
    fn send(&self, request: &Request) -> Result<Answer, String> {
        let address = request
            .address
            .strip_prefix("https://www.googleapis.com/")
            .unwrap();
        assert_eq!(request.access.unwrap().0, "key");
        let asked = format!("{:?} {address}", request.method);
        let is_now = |it: &mut Meanwhile| asked.contains(&it.0);
        let meanwhile = self.meanwhile.borrow_mut().take_if(is_now);
        if let Some((_, act)) = meanwhile {
            act(self);
        }
        self.asked.borrow_mut().push(asked);
        let mut refuses = self.refuses.borrow_mut();
        if let Some((left, answer)) = &mut *refuses {
            if *left == 0 {
                let answer = answer.clone();
                if *self.once.borrow() {
                    *refuses = None;
                }
                return answer;
            }
            *left -= 1;
        }
        let (place, query) = address.split_once('?').unwrap();
        let (kind, body) = request.body.unwrap_or_default();
        let id = place
            .rsplit_once("files")
            .unwrap()
            .1
            .trim_start_matches('/');
        let is_upload = place.starts_with("upload/");
        Ok(match request.method {
            Method::Get if id.is_empty() => self.list(query),
            Method::Get => self.get(id, query),
            Method::Patch => self.patch(id, query, kind, body),
            Method::Post if is_upload => {
                let mark = kind.strip_prefix("multipart/related; boundary=").unwrap();
                // The most that RFC 2046 lets it have.
                assert!(mark.len() <= 70, "{mark}");
                let end = format!("\r\n--{mark}--\r\n");
                let body = body.strip_suffix(end.as_bytes()).unwrap();
                let mut parts = Vec::new();
                let mut rest = body;
                // The two parts, each after its mark and a line with its kind.
                while let Some(part) = rest.strip_prefix(format!("--{mark}\r\n").as_bytes()) {
                    let end = part.windows(4).position(|it| it == b"\r\n\r\n").unwrap();
                    let kind = std::str::from_utf8(&part[..end]).unwrap();
                    let next = format!("\r\n--{mark}\r\n");
                    let next = part
                        .windows(next.len())
                        .position(|it| it == next.as_bytes());
                    let bytes = &part[end + 4..next.unwrap_or(part.len())];
                    parts.push((kind.strip_prefix("Content-Type: ").unwrap(), bytes));
                    rest = next.map_or(&[], |next| &part[next + 2..]);
                }
                let [(_, about), (kind, bytes)] = parts[..] else {
                    panic!("{parts:?}");
                };
                self.add(&serde_json::from_slice(about).unwrap(), kind, bytes)
            }
            Method::Post => self.add(&serde_json::from_slice(body).unwrap(), "", &[]),
        })
    }
}
