//! The addresses of the sign-in to a Google account (FR-77): the one that
//! opens in the browser, and the one the browser then brings back.

/// Access to the files that Notebook makes, and to no others.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

const PAGE: &str = "https://accounts.google.com/o/oauth2/v2/auth";

/// What the browser brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Brought {
    /// The user agreed: this code is to be changed for the access.
    Code(String),
    /// The user did not agree.
    Refused,
    /// It is not the answer waited for.
    Other,
}

/// `text` as it goes in an address or a form.
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 15] {
                let digit = char::from_digit(u32::from(half), 16).unwrap_or_default();
                out.push(digit.to_ascii_uppercase());
            }
        }
    }
    out
}

/// `fields` as a form sends them.
#[must_use]
pub fn form(fields: &[(&str, &str)]) -> String {
    let pairs = fields
        .iter()
        .map(|(name, value)| format!("{name}={}", escaped(value)));
    pairs.collect::<Vec<_>>().join("&")
}

/// The page where the user signs in and agrees. The browser then goes to
/// `back` with `state`, which tells this sign-in from any other.
#[must_use]
pub fn page(client: &str, back: &str, challenge: &str, state: &str) -> String {
    let fields = form(&[
        ("client_id", client),
        ("redirect_uri", back),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ]);
    format!("{PAGE}?{fields}")
}

/// What is in `target`, the path and query the browser asked for, for the
/// sign-in of this `state`.
#[must_use]
pub fn brought(target: &str, state: &str) -> Brought {
    let query = target.split_once('?').map_or("", |(_, query)| query);
    let field = |wanted: &str| {
        let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        pairs
            .find(|(name, _)| *name == wanted)
            .and_then(|(_, value)| unescaped(value))
    };
    if field("state").as_deref() != Some(state) {
        return Brought::Other;
    }
    match field("code") {
        Some(code) => Brought::Code(code),
        None => Brought::Refused,
    }
}

fn unescaped(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let (digits, rest) = part.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(digits, 16).ok()?);
        bytes.extend(rest.as_bytes());
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_has_a_meaning_in_an_address_is_escaped() {
        assert_eq!(escaped("aZ09-._~"), "aZ09-._~");
        assert_eq!(escaped("a b/c&d=ç"), "a%20b%2Fc%26d%3D%C3%A7");
        assert_eq!(form(&[("a", "1 2"), ("b", "/")]), "a=1%202&b=%2F");
    }

    #[test]
    fn the_page_asks_for_the_files_of_notebook_alone() {
        assert_eq!(
            page("id", "http://127.0.0.1:80", "abc", "xyz"),
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=id\
             &redirect_uri=http%3A%2F%2F127.0.0.1%3A80&response_type=code\
             &scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file\
             &code_challenge=abc&code_challenge_method=S256&state=xyz\
             &access_type=offline&prompt=consent"
        );
    }

    #[test]
    fn the_answer_is_the_one_of_this_sign_in() {
        let code = |code: &str| Brought::Code(code.to_owned());
        assert_eq!(brought("/?state=s&code=4%2F0A&scope=x", "s"), code("4/0A"));
        assert_eq!(brought("/?code=%C3%A7a&state=s", "s"), code("ça"));
        assert_eq!(
            brought("/?error=access_denied&state=s", "s"),
            Brought::Refused
        );
        assert_eq!(brought("/?state=other&code=a", "s"), Brought::Other);
        assert_eq!(brought("/?code=a", "s"), Brought::Other);
        assert_eq!(brought("/favicon.ico", "s"), Brought::Other);
    }

    #[test]
    fn a_code_badly_written_is_none() {
        for code in ["%", "%4", "%zz", "%ff", "%é"] {
            let target = format!("/?state=s&code={code}");
            assert_eq!(brought(&target, "s"), Brought::Refused, "{code}");
        }
    }
}
