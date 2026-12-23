//! The messages the page sends to Rust, as JSON.

use serde::Deserialize;

/// What the page says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// The page is drawn, fonts included: the window can be shown.
    Ready,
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
    }

    #[test]
    fn ignores_anything_else() {
        for body in ["", "ready", "{}", r#"{"type":"other"}"#] {
            assert_eq!(decode(body), None, "{body}");
        }
    }
}
