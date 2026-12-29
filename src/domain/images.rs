//! The images in a note: how their addresses go between the note and its file
//! (FR-85), which file each one is, and what an image is (FR-83).

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use super::link::decoded;

/// The folder of the images that came into Notebook, in the notes folder.
pub const FOLDER: &str = ".images";

/// What the address of an image of that folder starts with, in the note.
const SCHEME: &str = "notebook://";

/// The way from a note in the folder `from` to the images of the notes folder
/// `root`, ending in `/`, as a note's file has it. Always relative, so that it
/// holds on another computer.
#[must_use]
pub fn way(root: &Path, from: &Path) -> String {
    let shared = root
        .components()
        .zip(from.components())
        .take_while(|(one, other)| one == other)
        .count();
    let mut way = "../".repeat(from.components().count() - shared);
    for part in root.components().skip(shared) {
        way.push_str(&encoded(&part.as_os_str().to_string_lossy()));
        way.push('/');
    }
    way + FOLDER + "/"
}

/// `name` with what would end an address written as `%20` and the like.
fn encoded(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        if letter.is_ascii_whitespace() || "%()<>\\".contains(letter) {
            text.extend(format!("%{:02X}", u32::from(letter)).chars());
        } else {
            text.push(letter);
        }
    }
    text
}

/// The text of a note's file as the note shows it: the images of the folder
/// go by `notebook://` and their name. `way` is that of the note, and one
/// inside the notes folder, `inside`, may have been moved by another program:
/// however far up its images are said to be, they are the same.
#[must_use]
pub fn shown(text: &str, way: &str, inside: bool) -> String {
    replaced(text, |address| {
        let moved = || {
            let up = address.trim_start_matches("../");
            up.strip_prefix(FOLDER)?.strip_prefix('/')
        };
        let name = address
            .strip_prefix(way)
            .or_else(|| moved().filter(|_| inside))?;
        is_name(name).then(|| format!("{SCHEME}{name}"))
    })
}

/// The text of a note as its file has it, the other way round of [`shown`].
#[must_use]
pub fn filed(text: &str, way: &str) -> String {
    replaced(text, |address| {
        let name = address.strip_prefix(SCHEME)?;
        is_name(name).then(|| format!("{way}{name}"))
    })
}

fn is_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains('/')
}

/// The file that `address` is of, in a note in `folder`, or none when it is of
/// something else, such as the internet.
#[must_use]
pub fn file_of(root: &Path, folder: &Path, address: &str) -> Option<PathBuf> {
    if let Some(name) = address.strip_prefix(SCHEME) {
        let name = decoded(name)?;
        return is_name(&name).then(|| root.join(FOLDER).join(name));
    }
    let path = address.strip_prefix("file://").unwrap_or(address);
    if path.is_empty() || path.contains("://") {
        return None;
    }
    let mut place = PathBuf::new();
    for part in folder.join(decoded(path)?).components() {
        if part == Component::ParentDir {
            place.pop();
        } else {
            place.push(part);
        }
    }
    Some(place)
}

/// The type of the image that `bytes` are, or none when they are not one that
/// a note shows. It is what they have that counts, not a file's name.
#[must_use]
pub fn mime_of(bytes: &[u8]) -> Option<&'static str> {
    let starts = |mark: &[u8]| bytes.starts_with(mark);
    if starts(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if starts(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        Some("image/gif")
    } else if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if is_svg(bytes) {
        Some("image/svg+xml")
    } else {
        None
    }
}

/// The name in the folder of images for one that came in at `time`, in UTC,
/// with this code of what is in it (FR-84).
#[must_use]
pub fn image_name(time: &str, code: &str, mime: &str) -> String {
    let extension = match mime {
        "image/jpeg" => "jpg",
        "image/svg+xml" => "svg",
        _ => mime.trim_start_matches("image/"),
    };
    format!("{time}-{code}.{extension}")
}

/// The extensions that Notebook gives to images.
const KINDS: [&str; 5] = ["png", "jpg", "gif", "webp", "svg"];

/// Whether a file with this name is an image that a note can show.
#[must_use]
pub fn is_image(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    extension == "jpeg" || KINDS.contains(&extension.as_str())
}

/// The code in the name of an image that [`image_name`] named, or none when
/// it did not.
#[must_use]
pub fn code_of(name: &str) -> Option<&str> {
    let (stem, extension) = name.split_once('.')?;
    let (time, code) = stem.split_once('-')?;
    let fits = |text: &str, form: &str| {
        text.len() == form.len()
            && text
                .bytes()
                .zip(form.bytes())
                .all(|(byte, sign)| match sign {
                    b'0' => byte.is_ascii_digit(),
                    b'f' => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
                    _ => byte == sign,
                })
    };
    (KINDS.contains(&extension) && fits(time, "00000000T000000Z") && fits(code, "ffffffff"))
        .then_some(code)
}

/// Whether the first element of `bytes`, after what may come before it, is
/// that of an SVG.
fn is_svg(bytes: &[u8]) -> bool {
    let Ok(text) = str::from_utf8(bytes) else {
        return false;
    };
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            ">"
        } else {
            return rest.starts_with("<svg");
        };
        let Some((_, after)) = rest.split_once(end) else {
            return false;
        };
        rest = after.trim_start();
    }
}

/// `text` with the address of each image changed as `change` says, or left as
/// it is when it says none.
fn replaced(text: &str, change: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for address in addresses(text) {
        if let Some(new) = change(&text[address.clone()]) {
            out.push_str(&text[done..address.start]);
            out.push_str(&new);
            done = address.end;
        }
    }
    out.push_str(&text[done..]);
    out
}

/// Where the address of each image, `![text](address)`, is in `text`. What is
/// in code is no image.
fn addresses(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for part in prose(text) {
        let bytes = text.as_bytes();
        let mut at = part.start;
        while at < part.end {
            match bytes[at] {
                // What it escapes may be the start of an image or of code.
                b'\\' => at += 2,
                b'`' => at = after_code(&text[..part.end], at),
                b'!' if bytes.get(at + 1) == Some(&b'[') => {
                    let address = address_at(&text[..part.end], at + 1);
                    at = address.as_ref().map_or(at + 2, |address| address.end);
                    found.extend(address);
                }
                _ => at += 1,
            }
        }
    }
    found
}

/// Where the code opened by the backticks at `at` ends, or where they do when
/// nothing closes them.
fn after_code(text: &str, at: usize) -> usize {
    let run = |from: usize| text[from..].bytes().take_while(|&b| b == b'`').count();
    let open = run(at);
    let mut next = at + open;
    while let Some(found) = text[next..].find('`') {
        let count = run(next + found);
        next += found + count;
        if count == open {
            return next;
        }
    }
    at + open
}

/// Where the address is in the image whose text opens with the `[` at `open`.
fn address_at(text: &str, open: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut at = open;
    loop {
        match bytes.get(at)? {
            b'\\' => at += 1,
            b'[' => depth += 1,
            b']' => depth -= 1,
            _ => {}
        }
        at += 1;
        if depth == 0 {
            break;
        }
    }
    let rest = text.get(at..)?.strip_prefix('(')?;
    let inner = rest.trim_start();
    let (inner, ends): (_, &[char]) = match inner.strip_prefix('<') {
        Some(inner) => (inner, &['>', '\n']),
        None => (inner, &[')', ' ', '\t', '\n']),
    };
    let start = text.len() - inner.len();
    let end = start + inner.find(ends)?;
    Some(start..end)
}

/// The paragraphs of `text`, or what may be one: lines in a row that are
/// neither empty nor of a block of code.
fn prose(text: &str) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut in_list = false;
    // Whether what comes next goes on with the paragraph before it.
    let mut goes_on = false;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let range = start..start + line.len();
        start = range.end;
        let body = line.trim_start_matches([' ', '\t', '>']);
        let blank = body.trim().is_empty();
        let item = after_mark(body);
        let ticks = fence_of(item.unwrap_or(body));
        if let Some((sign, count)) = fence {
            let closes = |&(other, more, rest): &(char, usize, &str)| {
                other == sign && more >= count && rest.trim().is_empty()
            };
            if ticks.as_ref().is_some_and(closes) {
                fence = None;
            }
            goes_on = false;
        } else if let Some((sign, count, _)) = ticks {
            fence = Some((sign, count));
            goes_on = false;
        } else if blank {
            goes_on = false;
        } else {
            let indented = line.starts_with("    ") || line.starts_with('\t');
            in_list = item.is_some() || (in_list && (goes_on || line.starts_with([' ', '\t'])));
            if indented && !goes_on && !in_list {
                continue;
            }
            match parts.last_mut().filter(|_| goes_on) {
                Some(last) => last.end = range.end,
                None => parts.push(range),
            }
            goes_on = true;
        }
    }
    parts
}

/// What comes after the mark of a list's item, when `line` starts with one.
fn after_mark(line: &str) -> Option<&str> {
    let digits = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let rest = if digits.len() < line.len() {
        digits.strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+'])
    }?;
    rest.strip_prefix([' ', '\t']).map(str::trim_start)
}

/// The sign of the fence that `line` is, how many it has and what is after
/// them.
fn fence_of(line: &str) -> Option<(char, usize, &str)> {
    let sign = line.chars().next().filter(|sign| "`~".contains(*sign))?;
    let rest = line.trim_start_matches(sign);
    let count = line.len() - rest.len();
    (count >= 3 && !(sign == '`' && rest.contains('`'))).then_some((sign, count, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAY: &str = "../.images/";

    /// How a note in a folder of the notes folder shows `text`.
    fn show(text: &str) -> String {
        shown(text, WAY, true)
    }

    #[test]
    fn the_way_to_the_images_is_relative() {
        for (root, from, expected) in [
            ("/n", "/n", ".images/"),
            ("/n", "/n/a/b", "../../.images/"),
            (
                "/home/ana/My (own) notes",
                "/home/ana",
                "My%20%28own%29%20notes/.images/",
            ),
            ("/n", "/other/a", "../../n/.images/"),
        ] {
            assert_eq!(way(Path::new(root), Path::new(from)), expected);
        }
    }

    #[test]
    fn an_address_goes_and_comes_back() {
        for (file, note) in [
            ("![](../.images/a.png)", "![](notebook://a.png)"),
            (
                "x ![a [b] c](../.images/a.png \"T\") ![](../.images/b.png)\n",
                "x ![a [b] c](notebook://a.png \"T\") ![](notebook://b.png)\n",
            ),
            ("![é](<../.images/a b.png>)", "![é](<notebook://a b.png>)"),
            ("![a\\]b]( ../.images/a.png)", "![a\\]b]( notebook://a.png)"),
            ("| ![](../.images/a.png) |", "| ![](notebook://a.png) |"),
            (
                "[![](../.images/a.png)](b.md)",
                "[![](notebook://a.png)](b.md)",
            ),
            (
                "- a\n\n    ![](../.images/a.png)",
                "- a\n\n    ![](notebook://a.png)",
            ),
            (
                "1. a\n\n    ![](../.images/a.png)",
                "1. a\n\n    ![](notebook://a.png)",
            ),
            (
                "a\n    ![](../.images/a.png)",
                "a\n    ![](notebook://a.png)",
            ),
            ("a ` b ![](../.images/a.png)", "a ` b ![](notebook://a.png)"),
            (
                "`` a ` ![](../.images/a.png)",
                "`` a ` ![](notebook://a.png)",
            ),
            ("`a` ![](../.images/a.png)", "`a` ![](notebook://a.png)"),
            (
                "`a\n\n![](../.images/a.png) `",
                "`a\n\n![](notebook://a.png) `",
            ),
            (
                "```\na\n```\n![](../.images/a.png)",
                "```\na\n```\n![](notebook://a.png)",
            ),
            (
                "``` a ``` ![](../.images/a.png)",
                "``` a ``` ![](notebook://a.png)",
            ),
            ("``\n![](../.images/a.png)", "``\n![](notebook://a.png)"),
            ("![ ![](../.images/a.png)", "![ ![](notebook://a.png)"),
            ("\\\\![](../.images/a.png)", "\\\\![](notebook://a.png)"),
        ] {
            assert_eq!(show(file), note);
            assert_eq!(filed(note, WAY), file);
        }
    }

    #[test]
    fn what_is_no_image_of_the_folder_stays() {
        for text in [
            "",
            "../.images/a.png",
            "[a](../.images/a.png)",
            "! [a](../.images/a.png)",
            "!a(../.images/a.png)",
            "\\![a](../.images/a.png)",
            "![a] (../.images/a.png)",
            "![a](../.images/a.png",
            "![a",
            "![a\\",
            "![a]",
            "![a](../.images/)",
            "![a](../.images/..)",
            "![a](../.images/b/a.png)",
            "![a](../images/a.png)",
            "![a](b/.images/a.png)",
            "![a](/.images/a.png)",
            "![a](https://a.b/.images/a.png)",
            "`![](../.images/a.png)`",
            "`` ` ![](../.images/a.png) ``",
            "`a\n![](../.images/a.png)`",
            "```\n![](../.images/a.png)\n```",
            "~~~ `x`\n```\n![](../.images/a.png)\n~~~",
            "````\n```\n![](../.images/a.png)\n````",
            "```\n``` x\n![](../.images/a.png)",
            "> ```\n> ![](../.images/a.png)\n> ```",
            "- ```\n  ![](../.images/a.png)\n  ```",
            "    ![](../.images/a.png)",
            "a\n\n\t![](../.images/a.png)",
            "- a\n\nb\n\n    ![](../.images/a.png)",
        ] {
            assert_eq!(show(text), text);
        }
        for text in [
            "![](notebook://)",
            "![](notebook://a/b.png)",
            "`![](notebook://a.png)`",
        ] {
            assert_eq!(filed(text, WAY), text);
        }
    }

    #[test]
    fn a_note_moved_by_another_program_still_has_its_images() {
        for up in ["", "../", "../../"] {
            let text = format!("![]({up}.images/a.png)");
            assert_eq!(show(&text), "![](notebook://a.png)");
        }
        let near = "![](.images/a.png)";
        assert_eq!(
            shown(near, "../n/.images/", false),
            near,
            "of another folder"
        );
        let far = "![](../n/.images/a.png)";
        assert_eq!(shown(far, "../n/.images/", false), "![](notebook://a.png)");
    }

    #[test]
    fn the_file_of_an_address() {
        let file = |address| file_of(Path::new("/n"), Path::new("/n/a"), address);
        for (address, path) in [
            ("notebook://a.png", "/n/.images/a.png"),
            ("notebook://a%20b.png", "/n/.images/a b.png"),
            ("b.png", "/n/a/b.png"),
            ("./c%20d/b.png", "/n/a/c d/b.png"),
            ("../../b.png", "/b.png"),
            ("/x/b.png", "/x/b.png"),
            ("file:///x/b.png", "/x/b.png"),
        ] {
            assert_eq!(file(address), Some(path.into()), "{address}");
        }
        for address in [
            "",
            "https://a.b/c.png",
            "notebook://",
            "notebook://a%2Fb",
            "%ff",
        ] {
            assert_eq!(file(address), None, "{address}");
        }
    }

    #[test]
    fn an_image_is_named_after_its_time_and_code() {
        for (mime, extension) in [
            ("image/png", "png"),
            ("image/jpeg", "jpg"),
            ("image/gif", "gif"),
            ("image/webp", "webp"),
            ("image/svg+xml", "svg"),
        ] {
            let name = image_name("20261228T143205Z", "3fa94c1b", mime);
            assert_eq!(name, format!("20261228T143205Z-3fa94c1b.{extension}"));
            assert_eq!(code_of(&name), Some("3fa94c1b"));
        }
        for name in [
            "a.png",
            "20261228T143205Z-3fa94c1b",
            "20261228T143205Z-3fa94c1b.txt",
            "20261228T143205Z-3fa94c1b.png.png",
            "20261228T143205Z-3fa94c1.png",
            "20261228T143205Z-3FA94C1B.png",
            "20261228T143205Z-3fa94c1g.png",
            "20261228T143205-3fa94c1b.png",
            "20261228-143205Z-3fa94c1b.png",
            "2026122xT143205Z-3fa94c1b.png",
        ] {
            assert_eq!(code_of(name), None, "{name}");
        }
    }

    #[test]
    fn an_image_is_known_by_what_it_has() {
        for (bytes, mime) in [
            (&b"\x89PNG\r\n\x1a\n.."[..], Some("image/png")),
            (b"\xff\xd8\xff\xe0", Some("image/jpeg")),
            (b"GIF87a", Some("image/gif")),
            (b"GIF89a", Some("image/gif")),
            (b"RIFF....WEBPVP8", Some("image/webp")),
            (b"RIFF....WAVE", None),
            (b"....    WEBP", None),
            (b"<svg xmlns='a'/>", Some("image/svg+xml")),
            (
                b"\xef\xbb\xbf<?xml version='1.0'?>\n<!-- <a> -->\n<!DOCTYPE svg>\n<svg/>",
                Some("image/svg+xml"),
            ),
            (b"<html><svg/></html>", None),
            (b"<!-- <svg/>", None),
            (b"<svg \xff", None),
            (b"", None),
        ] {
            assert_eq!(mime_of(bytes), mime);
        }
    }
}
