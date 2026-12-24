//! One Notebook at a time (FR-58). The first listens on a socket; any other
//! says there that it was asked for, and goes.

use std::fs;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

/// How long the one that is open may take to say it heard.
const PATIENCE: Duration = Duration::from_secs(2);

/// The most that is read of what another says: a token is far shorter.
const MOST: u64 = 4096;

/// What starting led to.
#[derive(Debug)]
pub enum Instance {
    /// This is the first: others will be heard here.
    First(UnixListener),
    /// Another is open, and was told.
    Told,
}

/// Listens on the socket at `path`, unless another already does: it is then
/// given `token`, which lets it come to the front.
///
/// # Errors
///
/// When the socket cannot be made.
pub fn claim(path: &Path, token: &str) -> io::Result<Instance> {
    if tell(path, token).is_ok() {
        return Ok(Instance::Told);
    }
    // One that ended without taking its socket away left it there.
    fs::remove_file(path).ok();
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    UnixListener::bind(path).map(Instance::First)
}

fn tell(path: &Path, token: &str) -> io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.write_all(token.as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    // Its answer, without which it is as good as gone.
    stream.read_exact(&mut [0])
}

/// Hears those that come, and calls `on_asked` with the token of each. Only
/// returns when the socket fails.
pub fn listen(listener: &UnixListener, on_asked: impl Fn(String)) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            return;
        };
        stream.set_read_timeout(Some(PATIENCE)).ok();
        let mut token = String::new();
        let heard = Read::by_ref(&mut stream)
            .take(MOST)
            .read_to_string(&mut token);
        if heard.is_ok() && stream.write_all(b".").is_ok() {
            on_asked(token);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use super::*;
    use crate::infrastructure::test_support::TempPath;

    fn first(path: &Path) -> UnixListener {
        match claim(path, "").unwrap() {
            Instance::First(listener) => listener,
            Instance::Told => panic!("another is open"),
        }
    }

    #[test]
    fn the_second_tells_the_first() {
        let folder = TempPath::new();
        let path = folder.0.join("in/notebook.sock");
        let listener = first(&path);
        let (told, heard) = mpsc::channel();
        thread::spawn(move || listen(&listener, |token| told.send(token).unwrap()));
        assert!(matches!(claim(&path, "abc").unwrap(), Instance::Told));
        assert_eq!(heard.recv_timeout(PATIENCE).unwrap(), "abc");
        assert!(matches!(claim(&path, "").unwrap(), Instance::Told));
        assert_eq!(heard.recv_timeout(PATIENCE).unwrap(), "");
    }

    #[test]
    fn what_one_that_ended_left_is_taken_over() {
        let folder = TempPath::new();
        let path = folder.0.join("notebook.sock");
        drop(first(&path));
        assert!(path.exists());
        first(&path);
    }

    #[test]
    fn it_fails_where_no_socket_can_be() {
        let folder = TempPath::new();
        fs::write(&folder.0, "").unwrap();
        assert!(claim(&folder.0.join("notebook.sock"), "").is_err());
    }
}
