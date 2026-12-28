//! The rules for code that every agent follows, whatever its engine. An agent that breaks one is told after the edit, and
//! nothing is blocked.
//!
//! They are files, in the form of the engine that had them first. Each engine's recipe says how its engine learns of
//! them. One with a `question` needs a judge, a small model that answers it. references/engines.md has more.

use crate::File;

/// The folder that has `rules` in it, where a recipe ships the files.
pub const PARENT: &str = "code";

macro_rules! rules {
    ($($name:literal)*) => {
        &[$((
            concat!("code/rules/", $name, ".md"),
            include_bytes!(concat!("../rules/", $name, ".md")),
        )),*]
    };
}

const RULES: &[(&str, &[u8])] = rules![
    "code-commented-out"
    "code-failure-path-cleanup"
    "code-generic-name"
    "code-history-comment"
    "code-impossible-state-guard"
    "code-long-comment"
    "code-redundant-comment"
    "code-repeated-block"
    "py-bool-mode-param"
    "py-bool-positional"
    "py-deep-nesting"
    "py-how-naming"
    "py-legacy-typing"
    "py-magic-literal"
    "py-no-bare-except"
    "py-no-broad-except"
    "py-no-fstring-logging"
    "py-no-raise-e"
    "py-no-silent-except"
    "py-no-tiny-functions"
    "py-no-useless-reraise"
    "py-test-wiring"
    "py-untyped-boundary"
    "rb-controller-test-markup"
    "rb-query-in-loop"
    "rb-report-and-reraise"
    "rb-rescue-and-continue"
    "rb-test-setup-by-update"
    "rb-test-wiring"
    "rs-bool-mode-param"
    "rs-discarded-error"
    "rs-lossy-cast"
    "rs-sleep-in-test"
    "rs-unwrap-outside-tests"
    "sql-case-without-else"
    "sql-count-boolean-expression"
    "sql-cross-join-unnest"
    "sql-deterministic-row-number"
    "sql-direct-null-predicates"
    "sql-explicit-date-ranges"
    "sql-explicit-inner-join"
    "sql-join-fanout"
    "sql-late-filter"
    "sql-no-null-equality"
    "sql-null-safe-not-in"
    "sql-opaque-cte"
    "sql-prefer-ctes-over-derived-tables"
    "sql-union-all-by-default"
    "test-cannot-fail"
    "ts-catch-swallows-all"
    "ts-no-empty-catch"
    "ts-test-wiring"
];

/// The files, for a recipe to add to its own.
pub fn files() -> impl Iterator<Item = File> {
    RULES
        .iter()
        .map(|&(path, contents)| File { path, contents })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_rule_in_the_folder_is_shipped() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/rules");
        let there: BTreeSet<String> = std::fs::read_dir(folder)
            .expect("the folder")
            .map(|entry| entry.expect("a rule").file_name().into_string())
            .map(|name| format!("{PARENT}/rules/{}", name.expect("a plain name")))
            .collect();
        let shipped: BTreeSet<String> = files().map(|file| file.path.to_owned()).collect();
        assert_eq!(shipped, there);
    }
}
