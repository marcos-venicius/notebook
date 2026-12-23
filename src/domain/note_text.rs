//! A note's text and what its file has around it, so that a note opened and
//! saved with no edits gives the same bytes (FR-12).

/// The mark some editors put at the start of a UTF-8 file.
const BOM: &str = "\u{feff}";

/// The bytes of a file are not UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotUtf8;

/// The text of a note, as it is edited, with how its file writes it.
///
/// Lines in the text end in `\n`. A file whose every line ends in `\r\n` gets
/// them back when written. In a file of mixed endings each `\r` is part of
/// the text instead, so that every line keeps its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteText {
    text: String,
    bom: bool,
    crlf: bool,
}

impl NoteText {
    /// The note in a file of `bytes`.
    ///
    /// # Errors
    ///
    /// When they are not UTF-8.
    pub fn decode(bytes: Vec<u8>) -> Result<Self, NotUtf8> {
        let whole = String::from_utf8(bytes).map_err(|_| NotUtf8)?;
        let (bom, text) = match whole.strip_prefix(BOM) {
            Some(rest) => (true, rest.to_owned()),
            None => (false, whole),
        };
        let pairs = text.matches("\r\n").count();
        let crlf =
            pairs > 0 && pairs == text.matches('\n').count() && pairs == text.matches('\r').count();
        Ok(Self {
            text: if crlf {
                text.replace("\r\n", "\n")
            } else {
                text
            },
            bom,
            crlf,
        })
    }

    /// The text, as it is edited.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Puts `text` in place of what was there; the file keeps its form.
    pub fn set_text(&mut self, text: String) {
        self.text = text;
    }

    /// The bytes of the note's file.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut file = String::new();
        if self.bom {
            file.push_str(BOM);
        }
        if self.crlf {
            file.push_str(&self.text.replace('\n', "\r\n"));
        } else {
            file.push_str(&self.text);
        }
        file.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(file: &str) -> NoteText {
        NoteText::decode(file.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn plain_text_is_itself() {
        let note = decode("# a\n\nb");
        assert_eq!(note.text(), "# a\n\nb");
        assert_eq!(note.encode(), b"# a\n\nb");
    }

    #[test]
    fn uniform_crlf_is_edited_as_lf_and_written_back() {
        let mut note = decode("a\r\nb\r\n");
        assert_eq!(note.text(), "a\nb\n");
        assert_eq!(note.encode(), b"a\r\nb\r\n");
        note.set_text("a\nnew\nb\n".to_owned());
        assert_eq!(note.encode(), b"a\r\nnew\r\nb\r\n");
    }

    #[test]
    fn a_file_of_one_line_gets_lf_when_it_grows() {
        let mut note = decode("a");
        note.set_text("a\nb".to_owned());
        assert_eq!(note.encode(), b"a\nb");
    }

    #[test]
    fn mixed_endings_stay_in_the_text() {
        for file in ["a\r\nb\n", "a\r\nb\r", "a\rb\r", "a\r\r\nb"] {
            let note = decode(file);
            assert_eq!(note.text(), file, "{file:?}");
            assert_eq!(note.encode(), file.as_bytes(), "{file:?}");
        }
    }

    #[test]
    fn the_byte_order_mark_is_kept_out_of_the_text() {
        let mut note = decode("\u{feff}# a\r\n");
        assert_eq!(note.text(), "# a\n");
        assert_eq!(note.encode(), "\u{feff}# a\r\n".as_bytes());
        note.set_text(String::new());
        assert_eq!(note.encode(), "\u{feff}".as_bytes());
    }

    #[test]
    fn only_the_first_mark_is_the_files() {
        assert_eq!(decode("\u{feff}\u{feff}a").text(), "\u{feff}a");
    }

    #[test]
    fn other_encodings_are_refused() {
        assert_eq!(NoteText::decode(b"caf\xe9".to_vec()), Err(NotUtf8));
    }
}
