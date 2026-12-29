//! HTTPS, through the library that the webview already uses.

use gio::Cancellable;
use gio::glib::Bytes;
use gio::glib::translate::IntoGlib;
use soup::prelude::SessionExt;
use soup::{Message, MessageFlags, Session};

use crate::application::ports::{Answer, Method, Request, Web};

/// How long the other side may stay silent, in seconds.
const PATIENCE: u32 = 30;

/// The internet. Each thread has its own.
#[derive(Debug)]
pub struct Https(Session);

impl Default for Https {
    fn default() -> Self {
        let session = Session::new();
        session.set_timeout(PATIENCE);
        Self(session)
    }
}

impl Web for Https {
    fn send(&self, request: &Request) -> Result<Answer, String> {
        let method = match request.method {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Patch => "PATCH",
        };
        let message =
            Message::new(method, request.address).map_err(|_| request.address.to_owned())?;
        // Google never sends elsewhere, and the access is for no one else.
        message.set_flags(MessageFlags::NO_REDIRECT);
        if let (Some(access), Some(headers)) = (request.access, message.request_headers()) {
            headers.append("Authorization", &format!("Bearer {}", access.0));
        }
        if let Some((kind, body)) = request.body {
            let body = Bytes::from(body);
            message.set_request_body_from_bytes(Some(kind), Some(&body));
        }
        let body = self.0.send_and_read(&message, Cancellable::NONE);
        let body = body.map_err(|error| error.message().to_owned())?;
        Ok(Answer {
            status: u16::try_from(message.status().into_glib()).unwrap_or_default(),
            body: body.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use super::*;
    use crate::application::cloud::Secret;

    /// A place that gives `answer` to who comes, and what it was told.
    fn place(answer: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/a?b=c", listener.local_addr().unwrap());
        let told = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut told = String::new();
            while !told.ends_with("\r\n\r\n") {
                reader.read_line(&mut told).unwrap();
            }
            let length = told
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "));
            let mut body = vec![0; length.map_or(0, |length| length.parse().unwrap())];
            reader.read_exact(&mut body).unwrap();
            stream.write_all(answer.as_bytes()).unwrap();
            told + std::str::from_utf8(&body).unwrap()
        });
        (address, told)
    }

    #[test]
    fn it_asks_with_the_access_to_the_account() {
        let (address, told) = place("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n\u{e9}");
        let request = Request {
            method: Method::Get,
            address: &address,
            access: Some(&Secret("abc".to_owned())),
            body: None,
        };
        let body = "\u{e9}".as_bytes().to_vec();
        assert_eq!(
            Https::default().send(&request),
            Ok(Answer { status: 200, body })
        );
        let told = told.join().unwrap();
        assert!(told.starts_with("GET /a?b=c HTTP/1.1\r\n"), "{told}");
        assert!(told.contains("\r\nAuthorization: Bearer abc\r\n"), "{told}");
    }

    #[test]
    fn it_sends_a_form() {
        let (address, told) = place("HTTP/1.1 400 Bad\r\nContent-Length: 1\r\n\r\nx");
        let request = Request {
            method: Method::Post,
            address: &address,
            access: None,
            body: Some(("text/odd", b"a=1&b=2")),
        };
        let body = b"x".to_vec();
        assert_eq!(
            Https::default().send(&request),
            Ok(Answer { status: 400, body })
        );
        let told = told.join().unwrap();
        assert!(told.starts_with("POST /a?b=c HTTP/1.1\r\n"), "{told}");
        let kind = "\r\nContent-Type: text/odd\r\n";
        assert!(told.contains(kind), "{told}");
        assert!(told.ends_with("\r\n\r\na=1&b=2"), "{told}");
        assert!(!told.contains("Authorization"), "{told}");
    }

    #[test]
    fn with_no_answer_it_says_why() {
        let https = Https::default();
        assert_eq!(https.0.timeout(), PATIENCE);
        for address in ["http://127.0.0.1:1/", "nowhere"] {
            let request = Request {
                method: Method::Patch,
                address,
                access: None,
                body: None,
            };
            assert_ne!(https.send(&request).unwrap_err(), "");
        }
    }

    #[test]
    fn it_goes_nowhere_else() {
        let answer =
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n";
        let (address, _) = place(answer);
        let request = Request {
            method: Method::Get,
            address: &address,
            access: Some(&Secret("abc".to_owned())),
            body: None,
        };
        let status = Https::default().send(&request).map(|it| it.status);
        assert_eq!(status, Ok(302));
    }

    #[test]
    fn it_changes_what_is_there() {
        let (address, told) = place("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        let request = Request {
            method: Method::Patch,
            address: &address,
            access: None,
            body: Some(("text/odd", b"")),
        };
        assert!(Https::default().send(&request).is_ok());
        let told = told.join().unwrap();
        assert!(told.starts_with("PATCH /a?b=c HTTP/1.1\r\n"), "{told}");
    }
}
