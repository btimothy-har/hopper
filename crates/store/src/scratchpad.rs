//! The foreman's notes. They belong to a worksite, so the next floor there reads what the last one wrote.

use crate::conversations::key_taken;
use crate::{Result, Store, changes, fleet, stored};
use hopper_domain::conversations;
use hopper_domain::scratchpad::{
    NewEntry, check_is_rule, check_not_struck, check_room, check_search, entries_to_read,
    may_read_all, may_use, strike_reason,
};
use hopper_domain::{Caller, FloorId, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, EntriesResponse, Entry};
use rusqlite::{Connection, OptionalExtension, Params, params};

/// An entry as somebody wants to write it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteEntry {
    pub text: String,
    pub evidence: Option<String>,
    pub standing_rule: bool,
    /// Chosen by the sender. Writing again with the same key answers with the entry written the first time.
    pub key: Option<String>,
}

/// Which entries to look for. The default is the newest ones that stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntrySearch {
    /// Words to look for, spelled roughly. Blank finds everything.
    pub text: Option<String>,
    pub standing_rules_only: bool,
    pub with_struck: bool,
    pub limit: Option<usize>,
}

type RawEntry = (
    i64,
    String,
    String,
    Option<String>,
    bool,
    i64,
    Option<i64>,
    Option<String>,
);

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Entry>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT number, floor_id, text, evidence, standing_rule, at, struck_at, struck_reason
         FROM scratchpad_entries {which}"
    ))?;
    let rows = query.query_map(params, |r| -> rusqlite::Result<RawEntry> {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
            r.get(6)?,
            r.get(7)?,
        ))
    })?;
    rows.map(|row| {
        let (id, floor, text, evidence, standing_rule, at, struck_at, struck_reason) = row?;
        Ok(Entry {
            id,
            floor_id: stored::floor_id(&floor)?,
            text,
            evidence,
            standing_rule,
            at,
            struck_at,
            struck_reason,
        })
    })
    .collect()
}

fn one(db: &Connection, worksite: &WorksiteKey, id: i64) -> Result<Entry> {
    select(
        db,
        "WHERE worksite = ?1 AND number = ?2",
        params![worksite.as_str(), id],
    )?
    .pop()
    .ok_or_else(|| Refusal::not_found(format!("there is no note S{id} in this worksite")).into())
}

/// The words of standing rules, by number and in that order.
pub(crate) fn rules_by_number(
    db: &Connection,
    worksite: &WorksiteKey,
    numbers: &[i64],
) -> Result<Vec<String>> {
    let rule = |id: &i64| {
        let entry = one(db, worksite, *id)?;
        check_is_rule(*id, entry.standing_rule, entry.struck_at.is_some())?;
        Ok(entry.text)
    };
    numbers.iter().map(rule).collect()
}

impl Store {
    pub fn write_entry(
        &self,
        caller: &Caller,
        floor: &FloorId,
        wanted: &WriteEntry,
        now: i64,
    ) -> Result<Entry> {
        may_use(caller, floor)?;
        let new = NewEntry::new(
            &wanted.text,
            wanted.evidence.as_deref(),
            wanted.standing_rule,
        )?;
        let key = wanted.key.as_deref().map(conversations::key).transpose()?;
        self.write(|tx| {
            let worksite = fleet::worksite_of(tx, floor)?;
            if let Some(key) = &key {
                let used: Option<(i64, String)> = tx
                    .prepare_cached("SELECT number, floor_id FROM scratchpad_entries WHERE key = ?1")?
                    .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                match used {
                    Some((entry, by)) if by == floor.as_str() => return one(tx, &worksite, entry),
                    Some(_) => return Err(key_taken().into()),
                    None => {}
                }
            }
            let standing: usize = tx
                .prepare_cached(
                    "SELECT COUNT(*) FROM scratchpad_entries WHERE worksite = ?1 AND struck_at IS NULL",
                )?
                .query_row([worksite.as_str()], |r| r.get(0))?;
            check_room(standing)?;
            // No note is ever removed, so the number after the highest was never given out.
            let entry: i64 = tx.query_row(
                "INSERT INTO scratchpad_entries (worksite, number, floor_id, text, evidence, standing_rule, at, key)
                 SELECT ?1, COALESCE(MAX(number), 0) + 1, ?2, ?3, ?4, ?5, ?6, ?7
                 FROM scratchpad_entries WHERE worksite = ?1
                 RETURNING number",
                params![
                    worksite.as_str(),
                    floor.as_str(),
                    new.text,
                    new.evidence,
                    new.standing_rule,
                    now,
                    key
                ],
                |r| r.get(0),
            )?;
            changes::record(tx, now, &worksite, &ChangeBody::ScratchpadChanged { entry })?;
            one(tx, &worksite, entry)
        })
    }

    /// The best matches first, and among equals the newest. Evidence is left out.
    pub fn search_entries(
        &self,
        caller: &Caller,
        floor: &FloorId,
        search: &EntrySearch,
    ) -> Result<EntriesResponse> {
        may_use(caller, floor)?;
        let text = search.text.as_deref().filter(|t| !t.trim().is_empty());
        let limit = check_search(text, search.limit)?;
        let mut entries = self.read(|db| {
            select(
                db,
                "WHERE worksite = ?1 AND (?2 OR struck_at IS NULL) AND (NOT ?3 OR standing_rule = 1) ORDER BY number DESC",
                params![
                    fleet::worksite_of(db, floor)?.as_str(),
                    search.with_struck,
                    search.standing_rules_only
                ],
            )
        })?;
        if let Some(text) = text {
            let query = words_of(text);
            let mut scored: Vec<(u32, Entry)> = entries
                .into_iter()
                .map(|entry| (score(&query, &entry.text), entry))
                .filter(|(score, _)| *score > 0)
                .collect();
            // Stable, so equal scores stay newest first.
            scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            entries = scored.into_iter().map(|(_, entry)| entry).collect();
        }
        let more = entries.len().saturating_sub(limit);
        entries.truncate(limit);
        for entry in &mut entries {
            entry.evidence = None;
        }
        Ok(EntriesResponse { entries, more })
    }

    /// Entries by number, in the order asked for. Numbers that are not in this worksite are left out.
    pub fn read_entries(
        &self,
        caller: &Caller,
        floor: &FloorId,
        numbers: &[i64],
    ) -> Result<EntriesResponse> {
        may_use(caller, floor)?;
        let wanted = entries_to_read(numbers)?;
        self.read(|db| {
            let worksite = fleet::worksite_of(db, floor)?;
            let mut entries = Vec::with_capacity(wanted.len());
            for id in wanted {
                entries.extend(select(
                    db,
                    "WHERE worksite = ?1 AND number = ?2",
                    params![worksite.as_str(), id],
                )?);
            }
            Ok(EntriesResponse { entries, more: 0 })
        })
    }

    /// Everything in the worksite, oldest first, for the foreman's page.
    pub fn all_entries(&self, caller: &Caller, floor: &FloorId) -> Result<EntriesResponse> {
        may_read_all(caller, floor)?;
        self.read(|db| {
            let worksite = fleet::worksite_of(db, floor)?;
            let entries = select(
                db,
                "WHERE worksite = ?1 ORDER BY number",
                [worksite.as_str()],
            )?;
            Ok(EntriesResponse { entries, more: 0 })
        })
    }

    pub fn strike_entry(
        &self,
        caller: &Caller,
        floor: &FloorId,
        id: i64,
        reason: &str,
        now: i64,
    ) -> Result<Entry> {
        may_use(caller, floor)?;
        let reason = strike_reason(reason)?;
        self.write(|tx| {
            let worksite = fleet::worksite_of(tx, floor)?;
            let struck: Option<bool> = tx
                .prepare_cached(
                    "SELECT struck_at IS NOT NULL FROM scratchpad_entries WHERE worksite = ?1 AND number = ?2",
                )?
                .query_row(params![worksite.as_str(), id], |r| r.get(0))
                .optional()?;
            check_not_struck(id, struck.unwrap_or(false))?;
            tx.execute(
                "UPDATE scratchpad_entries SET struck_at = ?3, struck_reason = ?4 WHERE worksite = ?1 AND number = ?2",
                params![worksite.as_str(), id, now, reason],
            )?;
            // Refuses, and so undoes everything, when there is no such entry.
            let entry = one(tx, &worksite, id)?;
            changes::record(tx, now, &worksite, &ChangeBody::ScratchpadChanged { entry: id })?;
            Ok(entry)
        })
    }
}

/// The words of a text without accents, compatibility forms or case.
pub(crate) fn words_of(text: &str) -> Vec<String> {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    let folded: String = text.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    folded
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `a` and `b` are within `max` insertions, deletions, replacements or swaps of neighbours.
fn near(a: &[char], b: &[char], max: usize) -> bool {
    if a.len().abs_diff(b.len()) > max {
        return false;
    }
    let mut rows = vec![vec![0_usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            if i == 0 || j == 0 {
                rows[i][j] = i + j;
                continue;
            }
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()] <= max
}

fn word_score(query: &str, word: &str) -> u32 {
    if query == word {
        return 4;
    }
    let a: Vec<char> = query.chars().collect();
    let b: Vec<char> = word.chars().collect();
    // Short words and numbers match only as they are: `S12` is not nearly `S13`.
    if a.len() < 3 || b.len() < 3 || a.iter().chain(&b).any(|c| c.is_numeric()) {
        return 0;
    }
    if word.starts_with(query) {
        return 3;
    }
    if word.contains(query) {
        return 2;
    }
    let same_start = a.len() >= 4 && b.len() >= 4 && a[..4] == b[..4];
    let typos = if a.len() >= 8 { 2 } else { 1 };
    u32::from(same_start || near(&a, &b, typos))
}

pub(crate) fn score(query: &[String], text: &str) -> u32 {
    let words = words_of(text);
    query
        .iter()
        .map(|q| words.iter().map(|w| word_score(q, w)).max().unwrap_or(0))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::words_of;

    fn score(query: &str, text: &str) -> u32 {
        super::score(&words_of(query), text)
    }

    /// Pinned, so that searches keep finding what they found.
    #[test]
    fn fuzzy_matcher_scores() {
        let wait = "Waiting for kestrel-42's report on #12 before I propose the landing order for #12 and #14.";
        let merge =
            "Merge a pull request that only changes docs once its checks pass, without asking.";
        let retry = "Raise the retry limit before the release.";
        let sentences = "Show the user the prompt sentences before merging.";

        assert_eq!(score("landing order", wait), 8);
        assert_eq!(score("order", wait), 4);
        assert_eq!(score("land", wait), 3);
        assert_eq!(score("ndin", wait), 2);
        assert_eq!(score("lndin", wait), 0);
        assert_eq!(score("WAITING pull-request", wait), 4);
        assert_eq!(score("réport", wait), 4);
        assert_eq!(score("re\u{0301}port", wait), 4);
        assert_eq!(score("zzz", wait), 0);
        assert_eq!(score("", wait), 0);
        assert_eq!(score("on", wait), 4);
        assert_eq!(score("or", wait), 0);

        // NFKD beyond Latin é: non-decomposable stroke, Greek, Cyrillic, Vietnamese, compatibility forms.
        assert_eq!(score("ost", "øst"), 1);
        assert_eq!(score("αθηνα", "Αθήνα"), 4);
        assert_eq!(score("иод", "йод"), 4);
        assert_eq!(score("pho", "phở"), 4);
        assert_eq!(score("report", "ｒｅｐｏｒｔ"), 4);
        assert_eq!(score("fix", "ﬁx"), 4);

        // Shared 4-letter prefix ("merg") and adjacent swap / typo rules.
        assert_eq!(score("mrege", merge), 1);
        assert_eq!(score("limt", retry), 1);
        assert_eq!(score("merging", sentences), 4);
        assert_eq!(score("merging", merge), 1);
        assert_eq!(score("sentances", sentences), 1);

        // Numbers and words containing digits match only identically.
        assert_eq!(score("s12", "replaced by S12"), 4);
        assert_eq!(score("s12", "replaced by S13"), 0);
        assert_eq!(score("abcd1", "abcd2 and abcd10"), 0);
        assert_eq!(score("12", wait), 4);
        assert_eq!(score("12", "Waiting for the report on #120."), 0);

        // 8+ char query word allows 2 typos without sharing a 4-letter prefix; shorter allows 1.
        assert_eq!(score("alephnats", "elephants"), 1);
        assert_eq!(score("alephnat", "elephant"), 1);
        assert_eq!(score("alephat", "elephant"), 0);
        assert_eq!(score("elephnat", "elephant"), 1);
    }
}
