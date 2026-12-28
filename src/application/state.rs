//! What Notebook remembers between runs that is not a setting (FR-56): the
//! tabs, how each note was being read, the notes that are locked, the note
//! manager and the window.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The smallest window worth restoring, in logical pixels. A remembered size
/// below it is a mistake rather than a choice.
pub const MIN_WINDOW: (i32, i32) = (480, 360);

/// The window's size, in logical pixels, and whether it was maximized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Geometry {
    /// Width of the content area.
    pub width: i32,
    /// Height of the content area.
    pub height: i32,
    /// Whether the window was maximized.
    pub maximized: bool,
}

impl Geometry {
    /// This geometry made to fit: no smaller than [`MIN_WINDOW`] and no
    /// larger than `screen`, when the screen's size is known.
    #[must_use]
    pub fn clamped(self, screen: Option<(i32, i32)>) -> Self {
        let (max_width, max_height) = screen.unwrap_or((i32::MAX, i32::MAX));
        Self {
            width: self.width.min(max_width).max(MIN_WINDOW.0),
            height: self.height.min(max_height).max(MIN_WINDOW.1),
            maximized: self.maximized,
        }
    }
}

/// How a note is being read. The page works it out and takes it back; places
/// are counted as it counts them, in its own text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// The start of the first line on screen.
    pub top: usize,
    /// How far that line is above the top of the page, in pixels at 100%.
    pub offset: i32,
    /// Where the selection starts.
    pub anchor: usize,
    /// Where the caret is.
    pub head: usize,
    /// The zoom, in steps from 100% (FR-35).
    pub zoom: i32,
}

/// How the note manager is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManagerView {
    /// Whether it is open.
    pub open: bool,
    /// How far it is scrolled, in pixels.
    pub scroll: i32,
    /// The entry selected, by its path from the notes folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    /// The folders that are open.
    pub folders: Vec<String>,
}

/// A tab with a note that has a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptTab {
    /// The file.
    pub path: PathBuf,
    /// Whether it is the one on screen.
    #[serde(default)]
    pub shown: bool,
    /// How the note was being read.
    #[serde(flatten)]
    pub view: View,
}

/// What `state.toml` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The window; none until it is first shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<Geometry>,
    /// Whether notes take the whole width of the window (FR-60).
    pub wide: bool,
    /// The notes that are locked (FR-70).
    pub locked: BTreeSet<PathBuf>,
    /// The email of the Google account that is connected (FR-77).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// The note manager.
    pub manager: ManagerView,
    /// The tabs, in order.
    pub tabs: Vec<KeptTab>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn geometry(width: i32, height: i32) -> Geometry {
        Geometry {
            width,
            height,
            maximized: true,
        }
    }

    #[test]
    fn a_size_that_fits_is_kept() {
        let kept = geometry(800, 600);
        assert_eq!(kept.clamped(Some((1920, 1080))), kept);
        assert_eq!(kept.clamped(None), kept);
    }

    #[test]
    fn a_size_is_made_to_fit() {
        let screen = Some((1920, 1080));
        assert_eq!(geometry(4000, 3000).clamped(screen), geometry(1920, 1080));
        assert_eq!(geometry(3, 4).clamped(screen), geometry(480, 360));
        assert_eq!(geometry(3, 4).clamped(Some((9, 9))), geometry(480, 360));
    }

    #[test]
    fn what_is_missing_has_its_default() {
        let state: State = toml::from_str("[[tabs]]\npath = \"/n/a.md\"\nzoom = -2\n").unwrap();
        assert_eq!(
            state.tabs,
            [KeptTab {
                path: "/n/a.md".into(),
                shown: false,
                view: View {
                    zoom: -2,
                    ..View::default()
                }
            }]
        );
        assert_eq!(state.window, None);
        assert!(!state.wide);
        assert_eq!(state.manager, ManagerView::default());
    }

    #[test]
    fn it_is_read_as_it_was_written() {
        let state = State {
            window: Some(geometry(800, 600)),
            wide: true,
            locked: BTreeSet::from(["/n/c.md".into()]),
            account: Some("ana@example.com".to_owned()),
            manager: ManagerView {
                open: true,
                scroll: 30,
                selected: Some("A/b.md".to_owned()),
                folders: vec!["A".to_owned()],
            },
            tabs: vec![KeptTab {
                path: "/n/A/b.md".into(),
                shown: true,
                view: View {
                    top: 1,
                    offset: -4,
                    anchor: 2,
                    head: 3,
                    zoom: 5,
                },
            }],
        };
        let text = toml::to_string(&state).unwrap();
        assert_eq!(toml::from_str::<State>(&text).unwrap(), state);
    }
}
