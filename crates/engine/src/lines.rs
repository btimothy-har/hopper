//! Reads a conversation from a file that has one JSON object a line and is only ever added to, as more than one engine
//! keeps it. What a line means is the engine's own.

use crate::{EngineError, Entry, Page, Position};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// As much as one page reads, so that a long conversation does not have to fit into memory twice.
const PAGE_BYTES: u64 = 4 * 1024 * 1024;

fn failed(error: io::Error) -> EngineError {
    match error.kind() {
        io::ErrorKind::NotFound => EngineError::NoConversation,
        _ => EngineError::Failed(format!("the conversation could not be read: {error}")),
    }
}

/// The file of a conversation that is kept in one, if it is there.
pub fn file(path: &Path) -> Result<std::path::PathBuf, EngineError> {
    match std::fs::metadata(path) {
        Ok(found) if found.is_file() => Ok(path.to_owned()),
        Ok(_) => Err(EngineError::NoConversation),
        Err(error) => Err(failed(error)),
    }
}

/// What the whole lines say, and how long they are together. A line without an end is still being written.
fn entries(bytes: &[u8], add: impl Fn(&Value, &mut Vec<Entry>)) -> (Vec<Entry>, usize) {
    let end = bytes.iter().rposition(|byte| *byte == b'\n');
    let whole = end.map_or(0, |end| end + 1);
    let mut entries = Vec::new();
    for line in bytes[..whole].split(|byte| *byte == b'\n') {
        // A line that cannot be read is one that the engine could not either. The rest still counts.
        if let Ok(line) = serde_json::from_slice::<Value>(line) {
            add(&line, &mut entries);
        }
    }
    (entries, whole)
}

/// One page of the conversation in `path`. `add` says what a line of it means, which may be nothing.
pub fn read(
    path: &Path,
    from: Position,
    add: impl Fn(&Value, &mut Vec<Entry>),
) -> Result<Page, EngineError> {
    let mut file = File::open(path).map_err(failed)?;
    file.seek(SeekFrom::Start(from.0)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(PAGE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 == PAGE_BYTES && !bytes.contains(&b'\n') {
        // One line that is longer than a page.
        let mut byte = [0];
        while byte != *b"\n" && file.read(&mut byte).map_err(failed)? == 1 {
            bytes.push(byte[0]);
        }
    }
    let (entries, whole) = entries(&bytes, add);
    Ok(Page {
        entries,
        next: Position(from.0 + whole as u64),
    })
}

/// What the last page's worth of the conversation in `path` says. A line that begins before that is left out.
pub fn newest(
    path: &Path,
    add: impl Fn(&Value, &mut Vec<Entry>),
) -> Result<Vec<Entry>, EngineError> {
    let mut file = File::open(path).map_err(failed)?;
    let length = file.metadata().map_err(failed)?.len();
    let mut bytes = Vec::new();
    let mut begins = 0;
    if let Some(before) = length.checked_sub(PAGE_BYTES + 1) {
        // From one byte earlier, which says whether a line begins right there.
        file.seek(SeekFrom::Start(before)).map_err(failed)?;
        file.read_to_end(&mut bytes).map_err(failed)?;
        let end = bytes.iter().position(|byte| *byte == b'\n');
        begins = end.map_or(bytes.len(), |end| end + 1);
    } else {
        file.read_to_end(&mut bytes).map_err(failed)?;
    }
    Ok(entries(&bytes[begins..], add).0)
}

/// A field that is text, or nothing.
pub fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

/// Reads a time in the one form that JavaScript writes: `2026-12-25T01:02:03.456Z`.
pub fn milliseconds(time: &str) -> Option<i64> {
    let shape = "0000-00-00T00:00:00.000Z";
    let fits = time.len() == shape.len()
        && time.bytes().zip(shape.bytes()).all(|(byte, like)| {
            if like == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == like
            }
        });
    if !fits {
        return None;
    }
    let number = |from: usize, to: usize| time[from..to].parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    // Days since 1970, counting years from March so that a leap day comes last.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days =
        year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 719_469;
    let seconds = ((days * 24 + number(11, 13)?) * 60 + number(14, 16)?) * 60 + number(17, 19)?;
    Some(seconds * 1000 + number(20, 23)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EntryKind;

    #[test]
    fn times_are_read() {
        assert_eq!(milliseconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(
            milliseconds("2000-02-29T12:00:00.001Z"),
            Some(951_825_600_001)
        );
        assert_eq!(
            milliseconds("2026-12-25T01:02:03.456Z"),
            Some(1_798_160_523_456)
        );
        for bad in [
            "",
            "2026-12-25",
            "2026-12-25T01:02:03.456+",
            "é026-12-25T01:02:03.456Z",
        ] {
            assert_eq!(milliseconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_line_that_is_still_being_written_waits_for_the_next_page() {
        let path = std::env::temp_dir().join(format!("hopper-half-{}.jsonl", std::process::id()));
        let told = |text: &str| EntryKind::Told { text: text.into() };
        let read = |from: Position| {
            let page = read(&path, from, |line, entries| {
                let kind = told(line.as_str().expect("words"));
                entries.push(Entry { at: None, kind });
            });
            page.unwrap()
        };
        std::fs::write(&path, "\"one\"\nnot json\n\"two\"").unwrap();
        let first = read(Position::default());
        std::fs::write(&path, "\"one\"\nnot json\n\"two\"\n").unwrap();
        let second = read(first.next);
        std::fs::remove_file(&path).unwrap();
        let kinds = |page: Page| page.entries.into_iter().map(|entry| entry.kind);
        assert!(kinds(first).eq([told("one")]));
        assert!(kinds(second).eq([told("two")]));
    }

    #[test]
    fn the_newest_of_a_long_conversation_is_its_end() {
        let path = std::env::temp_dir().join(format!("hopper-long-{}.jsonl", std::process::id()));
        let said = |text: String| EntryKind::Said { text };
        let add = |line: &Value, entries: &mut Vec<Entry>| {
            let text = line.as_str().expect("words")[..6].to_owned();
            entries.push(Entry {
                at: None,
                kind: said(text),
            });
        };
        let line = |n: usize| format!("\"{n:06}{}\"\n", "x".repeat(1015));
        assert_eq!(line(0).len(), 1024);
        // Two pages and a half, and in the second case the last page begins in the middle of a line.
        let lines = usize::try_from(PAGE_BYTES).expect("small") / 1024;
        let all: String = (0..lines * 5 / 2).map(line).collect();
        for (more, left_out) in [("", 0), ("\"000000\"\n", 1)] {
            std::fs::write(&path, format!("{all}{more}")).unwrap();
            let newest = newest(&path, add).unwrap();
            let first = said(format!("{:06}", lines * 3 / 2 + left_out));
            assert_eq!(newest[0].kind, first);
            assert_eq!(newest.len(), lines);
        }
        // All of a short one, without what is still being written.
        std::fs::write(&path, format!("{}{}\"half", line(1), line(2))).unwrap();
        assert_eq!(newest(&path, add).unwrap().len(), 2);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(newest(&path, add), Err(EngineError::NoConversation));
    }
}
