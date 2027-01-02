//! The form of the file: a first line that says what it is, lines of JSON, the bytes of files between them, and a sum
//! at the end. Whatever is read is counted before it is kept.

use super::{Head, Limits, damaged};
use crate::{Result, StoreError};
use hopper_domain::Refusal;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fmt::Display;
use std::io::{BufRead, Read, Write};

const FIRST_LINE: &[u8] = b"hopper-worksite 1\n";
/// What the first line of every version begins with.
const EVERY_VERSION: &[u8] = b"hopper-worksite ";

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Line {
    /// Where the row has a column of bytes, it has their number, and they come after it with a line break.
    Row {
        table: String,
        row: Map<String, Value>,
    },
    /// That many bytes come after it, and a line break.
    File { file: String, size: u64 },
    /// The sum of everything before this line.
    End { end: String },
}

pub(super) fn broken(what: &str, error: &dyn Display) -> StoreError {
    StoreError::Broken(format!("{what} for a worksite that moves: {error}"))
}

fn sum(of: Sha256) -> String {
    of.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) struct Writer<W> {
    out: W,
    sum: Sha256,
    limits: Limits,
    all: u64,
    lines: u64,
}

impl<W: Write> Writer<W> {
    pub fn new(out: W, limits: Limits) -> Self {
        Self {
            out,
            sum: Sha256::new(),
            limits,
            all: 0,
            lines: 0,
        }
    }

    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        self.all += bytes.len() as u64;
        if self.all > self.limits.all || self.lines > self.limits.lines {
            // Nobody could import it.
            return Err(Refusal::conflict("this worksite is too large for one file").into());
        }
        self.sum.update(bytes);
        self.out
            .write_all(bytes)
            .map_err(|e| broken("write the file", &e))
    }

    /// `called` says what it is in words for the person, for when it is too large.
    fn json(&mut self, what: &impl Serialize, called: impl FnOnce() -> String) -> Result<()> {
        let mut line = serde_json::to_vec(what).map_err(|e| broken("write a line", &e))?;
        line.push(b'\n');
        self.lines += line.len() as u64;
        if line.len() as u64 > self.limits.line {
            let called = called();
            return Err(Refusal::conflict(format!(
                "{called} is too large for a worksite's file: make it shorter, and then export again"
            ))
            .into());
        }
        self.put(&line)
    }

    pub fn head(&mut self, head: &Head) -> Result<()> {
        self.put(FIRST_LINE)?;
        self.json(head, || "what is set for this worksite".to_owned())
    }

    pub fn line(&mut self, line: &Line, called: impl FnOnce() -> String) -> Result<()> {
        self.json(line, called)
    }

    pub fn file(&mut self, id: &str, content: &[u8]) -> Result<()> {
        let line = Line::File {
            file: id.to_owned(),
            size: content.len() as u64,
        };
        self.json(&line, || "a file".to_owned())?;
        self.bytes(content)
    }

    /// The bytes that the line before said would come.
    pub fn bytes(&mut self, content: &[u8]) -> Result<()> {
        self.put(content)?;
        self.put(b"\n")
    }

    pub fn end(mut self) -> Result<()> {
        let end = sum(self.sum.clone());
        self.json(&Line::End { end }, || "the end".to_owned())?;
        self.out.flush().map_err(|e| broken("write the file", &e))
    }
}

fn cut_off() -> StoreError {
    Refusal::invalid("this file is cut off or was damaged: copy it again, or export it again")
        .into()
}

fn too_large() -> StoreError {
    Refusal::invalid("this file is larger than one that Hopper writes").into()
}

pub(super) struct Reader<R> {
    from: R,
    sum: Sha256,
    limits: Limits,
    all: u64,
    lines: u64,
}

impl<R: BufRead> Reader<R> {
    pub fn new(from: R, limits: Limits) -> Result<Self> {
        let mut reader = Self {
            from,
            sum: Sha256::new(),
            limits,
            all: 0,
            lines: 0,
        };
        let mut first = Vec::new();
        reader
            .from
            .by_ref()
            .take(FIRST_LINE.len() as u64)
            .read_to_end(&mut first)
            .map_err(|e| broken("read the file", &e))?;
        if first != FIRST_LINE {
            let why = if first.starts_with(EVERY_VERSION) {
                "this file was written by a newer Hopper: upgrade this one first"
            } else {
                "this is not a worksite that Hopper exported: choose the file that Export gave you"
            };
            return Err(Refusal::invalid(why).into());
        }
        reader.count(&first)?;
        Ok(reader)
    }

    fn count(&mut self, bytes: &[u8]) -> Result<()> {
        self.all += bytes.len() as u64;
        if self.all > self.limits.all || self.lines > self.limits.lines {
            return Err(too_large());
        }
        self.sum.update(bytes);
        Ok(())
    }

    fn raw(&mut self) -> Result<Vec<u8>> {
        let mut line = Vec::new();
        self.from
            .by_ref()
            .take(self.limits.line)
            .read_until(b'\n', &mut line)
            .map_err(|e| broken("read the file", &e))?;
        self.lines += line.len() as u64;
        match line.last() {
            Some(b'\n') => Ok(line),
            _ if line.len() as u64 == self.limits.line => Err(too_large()),
            _ => Err(cut_off()),
        }
    }

    pub fn head(&mut self) -> Result<Head> {
        let line = self.raw()?;
        self.count(&line)?;
        serde_json::from_slice(&line).map_err(|_| damaged())
    }

    /// The next line. The last one has been held against what came before it, and nothing may come after it.
    pub fn line(&mut self) -> Result<Line> {
        let raw = self.raw()?;
        let line = serde_json::from_slice(&raw).map_err(|_| damaged())?;
        if let Line::End { end } = &line {
            let mut after = [0];
            let more = self
                .from
                .read(&mut after)
                .map_err(|e| broken("read the file", &e))?;
            if *end != sum(self.sum.clone()) || more > 0 {
                return Err(cut_off());
            }
        }
        self.count(&raw)?;
        Ok(line)
    }

    /// The bytes that a line said would come.
    pub fn bytes(&mut self, size: u64) -> Result<Vec<u8>> {
        if size > hopper_domain::attachments::MAX_SIZE as u64 {
            return Err(too_large());
        }
        let mut content = Vec::new();
        self.from
            .by_ref()
            .take(size + 1)
            .read_to_end(&mut content)
            .map_err(|e| broken("read the file", &e))?;
        self.count(&content)?;
        if content.len() as u64 != size + 1 || content.pop() != Some(b'\n') {
            return Err(cut_off());
        }
        Ok(content)
    }
}
