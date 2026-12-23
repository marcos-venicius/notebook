//! The messages the page sends to Rust, as JSON.

use serde::Deserialize;

/// What the page says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// The page is drawn, fonts included: the window can be shown.
    Ready,
    /// A link was opened (FR-08), with its address as the note has it.
    OpenLink {
        /// The address.
        address: String,
    },
}

/// The message in `body`, or `None` when it is not one.
#[must_use]
pub fn decode(body: &str) -> Option<Message> {
    serde_json::from_str(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_message() {
        assert_eq!(decode(r#"{"type":"ready"}"#), Some(Message::Ready));
        assert_eq!(
            decode(r#"{"type":"open_link","address":"https://a.b"}"#),
            Some(Message::OpenLink {
                address: "https://a.b".to_owned()
            })
        );
    }

    #[test]
    fn ignores_anything_else() {
        for body in ["", "ready", "{}", r#"{"type":"other"}"#] {
            assert_eq!(decode(body), None, "{body}");
        }
    }
}
