//! The files beside a payload. Nothing about one is believed: what it is, its content says.

use crate::attachments::AttachmentType;
use crate::text::breaks_a_line;

const MAX_NAME: usize = 400;

/// A file of a walkthrough, under the name that the payload has for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FileType {
    #[cfg_attr(feature = "serde", serde(rename = "image/png"))]
    Png,
    #[cfg_attr(feature = "serde", serde(rename = "image/jpeg"))]
    Jpeg,
    #[cfg_attr(feature = "serde", serde(rename = "image/gif"))]
    Gif,
    #[cfg_attr(feature = "serde", serde(rename = "image/webp"))]
    Webp,
    /// A browser draws it without running what is in it, as long as it is the source of an `<img>`.
    #[cfg_attr(feature = "serde", serde(rename = "image/svg+xml"))]
    Svg,
    /// Any other text in UTF-8, so also a web page.
    #[cfg_attr(feature = "serde", serde(rename = "text/plain"))]
    Text,
}

impl FileType {
    pub const ALL: [Self; 6] = [
        Self::Png,
        Self::Jpeg,
        Self::Gif,
        Self::Webp,
        Self::Svg,
        Self::Text,
    ];

    /// What a file is, or nothing for one that no walkthrough can show.
    pub fn of(content: &[u8]) -> Option<Self> {
        match AttachmentType::of(content) {
            AttachmentType::Png => return Some(Self::Png),
            AttachmentType::Jpeg => return Some(Self::Jpeg),
            AttachmentType::Gif => return Some(Self::Gif),
            AttachmentType::Webp => return Some(Self::Webp),
            AttachmentType::Pdf | AttachmentType::Text | AttachmentType::Other => {}
        }
        let text = std::str::from_utf8(content).ok()?;
        Some(if is_svg(text) { Self::Svg } else { Self::Text })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Svg => "image/svg+xml",
            Self::Text => "text/plain",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == raw)
    }

    pub fn is_picture(self) -> bool {
        self != Self::Text
    }

    /// An SVG is a text too, and somebody may want to show its source.
    pub(super) fn is_text(self) -> bool {
        matches!(self, Self::Svg | Self::Text)
    }
}

/// Whether the first element of a text is an `<svg>`. What may stand before it is skipped.
fn is_svg(text: &str) -> bool {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = match rest {
            _ if rest.starts_with("<?") => "?>",
            _ if rest.starts_with("<!--") => "-->",
            _ if rest.starts_with("<!") => ">",
            _ => break,
        };
        let Some(at) = rest.find(end) else {
            return false;
        };
        rest = rest[at + end.len()..].trim_start();
    }
    let after = rest.strip_prefix("<svg");
    after.is_some_and(|after| after.starts_with([' ', '\t', '\r', '\n', '>', '/']))
}

/// The one plain form of a path, in a folder or a repository, or nothing when it leads out of it.
pub fn file_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    if name.starts_with('/') || name.chars().count() > MAX_NAME {
        return None;
    }
    let parts: Vec<&str> = name
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    let is_plain =
        |part: &&str| *part != ".." && !part.chars().any(|c| c == '\\' || breaks_a_line(c));
    let plain = parts.join("/");
    // What is left may begin or end with a blank, as in `./ a`. Read again, that would be another name.
    (!plain.is_empty() && plain.trim() == plain && parts.iter().all(is_plain)).then_some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_what_its_content_says() {
        let svg = "<?xml version=\"1.0\"?>\n<!-- a > b -->\n<!DOCTYPE svg>\n<svg xmlns=\"x\"/>";
        for (content, kind) in [
            (&b"\x89PNG\r\n\x1a\nrest"[..], Some(FileType::Png)),
            (svg.as_bytes(), Some(FileType::Svg)),
            (b"<svg>", Some(FileType::Svg)),
            (b"<svgs>", Some(FileType::Text)),
            (b"<p>an <svg> in it</p>", Some(FileType::Text)),
            (b"<!-- never closed <svg>", Some(FileType::Text)),
            (b"a\x08b, as a program printed it", Some(FileType::Text)),
            (b"%PDF-1.7 \xff", None),
            (b"\xff\xfe\x00", None),
        ] {
            assert_eq!(FileType::of(content), kind, "{content:?}");
        }
        for kind in FileType::ALL {
            assert_eq!(FileType::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn a_name_has_one_form_and_leads_nowhere_else() {
        assert_eq!(file_name(" ./a//b.png "), Some("a/b.png".into()));
        for bad in [
            "",
            ".",
            "/etc/passwd",
            "../a",
            "a/../../b",
            "a\\b",
            "a\nb",
            "./ a",
            "./ ..",
            "a /.",
        ] {
            assert_eq!(file_name(bad), None, "{bad:?}");
        }
        assert_eq!(file_name(&"a".repeat(401)), None);
    }
}
