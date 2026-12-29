//! Where the browser comes back to after the sign-in (FR-77): a port of this
//! computer, open only meanwhile.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use gio::glib::{self, Checksum, ChecksumType};

use crate::application::ports::Door;

/// How long the browser may take to say all that it wants.
const PATIENCE: Duration = Duration::from_secs(2);

/// How long to rest between looks at the port.
const REST: Duration = Duration::from_millis(20);

/// The most that is read of what the browser says.
const MOST: u64 = 16_384;

/// A port of this computer.
#[derive(Debug)]
pub struct Port {
    listener: TcpListener,
    address: SocketAddr,
}

impl Port {
    /// Opens one that is free.
    ///
    /// # Errors
    ///
    /// When there is none.
    pub fn open() -> Result<Self, String> {
        let open = || {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            Ok(Self { listener, address })
        };
        open().map_err(|error: io::Error| error.to_string())
    }
}

impl Door for Port {
    fn address(&self) -> String {
        format!("http://{}", self.address)
    }

    fn hear(&self, time: Duration, answer: &mut dyn FnMut(&str) -> Option<String>) {
        let start = Instant::now();
        loop {
            if let Ok((stream, _)) = self.listener.accept() {
                // One that says nothing that makes sense is let go.
                serve(&stream, answer).ok();
                return;
            }
            if start.elapsed() >= time {
                return;
            }
            thread::sleep(REST);
        }
    }
}

/// What the browser says, until a moment: one that says little by little does
/// not keep the port for itself.
struct Heard<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl Read for Heard<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        // With no time left, this is an error.
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(into)
    }
}

fn serve(stream: &TcpStream, answer: &mut dyn FnMut(&str) -> Option<String>) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let until = Instant::now() + PATIENCE;
    let mut lines = BufReader::new(Heard { stream, until }.take(MOST)).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    // The rest is read too: closing before would cut the answer short.
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let mut words = first.split(' ');
    let shown = match (words.next(), words.next()) {
        (Some("GET"), Some(target)) => answer(target),
        _ => None,
    };
    let status = if shown.is_some() {
        "200 OK"
    } else {
        "404 Not Found"
    };
    let body = shown.unwrap_or_default();
    write!(
        &mut &*stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The page that says `text`, without what an address or a tag could hide in it.
#[must_use]
pub fn page_saying(text: &str) -> String {
    let text = glib::markup_escape_text(text);
    format!(
        "<!doctype html><title>Notebook</title><style>body{{display:grid;place-content:center;\
         min-height:90vh;margin:0;font:18px system-ui;color-scheme:light dark}}</style><p>{text}"
    )
}

/// A new text that no one can guess, and its SHA-256, both as PKCE has them.
///
/// # Errors
///
/// When the system gives nothing random.
pub fn proof() -> Result<(String, String), String> {
    let mut bytes = [0; 32];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|error| error.to_string())?;
    let text = in_letters(&bytes);
    let hash = hash(&text).ok_or("SHA-256")?;
    Ok((text, hash))
}

fn hash(text: &str) -> Option<String> {
    let mut checksum = Checksum::new(ChecksumType::Sha256)?;
    checksum.update(text.as_bytes());
    Some(in_letters(&checksum.digest()))
}

/// Base64, with what an address takes as it is.
fn in_letters(bytes: &[u8]) -> String {
    glib::base64_encode(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the browser gets for `said`, while the port waits for it.
    fn said(port: &Port, said: &'static str, shown: Option<&str>) -> (String, Vec<String>) {
        let address = port.address;
        let browser = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.write_all(said.as_bytes()).unwrap();
            let mut got = String::new();
            stream.read_to_string(&mut got).unwrap();
            got
        });
        let mut targets = Vec::new();
        port.hear(Duration::from_secs(5), &mut |target| {
            targets.push(target.to_owned());
            shown.map(str::to_owned)
        });
        (browser.join().unwrap(), targets)
    }

    #[test]
    fn the_browser_gets_what_it_is_to_show() {
        let port = Port::open().unwrap();
        assert!(port.address().starts_with("http://127.0.0.1:"));
        assert!(!port.address().ends_with(":0"));
        let asked = "GET /?code=a HTTP/1.1\r\nHost: a\r\n\r\n";
        let (got, targets) = said(&port, asked, Some("Até"));
        assert!(got.starts_with("HTTP/1.1 200 OK\r\n"), "{got}");
        assert!(got.contains("\r\nContent-Length: 4\r\n"), "{got}");
        assert!(got.ends_with("\r\n\r\nAté"), "{got}");
        assert_eq!(targets, ["/?code=a"]);
        let (got, _) = said(&port, asked, None);
        assert!(got.starts_with("HTTP/1.1 404 Not Found\r\n"), "{got}");
    }

    #[test]
    fn what_is_no_page_asked_for_is_not_heard() {
        let port = Port::open().unwrap();
        for odd in ["POST /?code=a HTTP/1.1\r\n\r\n", "GET\r\n\r\n", "\r\n\r\n"] {
            let (got, targets) = said(&port, odd, Some("a"));
            assert!(got.starts_with("HTTP/1.1 404"), "{got}");
            assert_eq!(targets, [] as [String; 0]);
        }
    }

    #[test]
    fn one_that_says_little_by_little_is_let_go() {
        let port = Port::open().unwrap();
        let address = port.address;
        let slow = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            let start = Instant::now();
            // Until it is let go, or for much longer than it should be.
            while stream.write_all(b"a").is_ok() && start.elapsed() < PATIENCE * 3 {
                thread::sleep(Duration::from_millis(100));
            }
        });
        let start = Instant::now();
        port.hear(PATIENCE * 3, &mut |_| panic!("it asked for nothing"));
        assert!(start.elapsed() < PATIENCE * 2);
        slow.join().unwrap();
    }

    #[test]
    fn it_waits_no_longer_than_it_is_told() {
        let port = Port::open().unwrap();
        let start = Instant::now();
        let time = Duration::from_millis(60);
        port.hear(time, &mut |_| panic!("no one came"));
        assert!(start.elapsed() >= time);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn the_page_says_the_text() {
        let page = page_saying("a <b>");
        assert!(page.starts_with("<!doctype html>"), "{page}");
        assert!(page.ends_with("<p>a &lt;b&gt;"), "{page}");
    }

    #[test]
    fn a_proof_is_new_each_time_and_has_its_hash() {
        let (text, hash_of_it) = proof().unwrap();
        assert_eq!((text.len(), hash_of_it.len()), (43, 43));
        assert_eq!(hash(&text), Some(hash_of_it));
        assert_ne!(proof().unwrap().0, text);
        // The example of RFC 7636.
        let text = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let hash_of_it = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(hash(text).as_deref(), Some(hash_of_it));
        assert_eq!(in_letters(&[251, 255]), "-_8");
    }
}
