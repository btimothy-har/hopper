//! Adds up what each model used, from omp's record of a conversation. Subagents have theirs in folders below it.

use crate::transcript::conversations;
use hopper_engine::Used;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Nothing for what cannot be read: a check counts with or without this.
pub fn read(folder: &Path) -> Vec<Used> {
    let mut found = BTreeMap::new();
    for path in conversations(folder) {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for line in text.lines() {
            let line: Value = serde_json::from_str(line).unwrap_or_default();
            count(&line["message"], &mut found);
        }
    }
    found.into_values().collect()
}

fn count(message: &Value, found: &mut BTreeMap<String, Used>) {
    let (Some(provider), Some(model)) = (message["provider"].as_str(), message["model"].as_str())
    else {
        return;
    };
    let tokens = |name: &str| message["usage"][name].as_u64().unwrap_or(0);
    let model = format!("{provider}/{model}");
    let used = found.entry(model.clone()).or_insert(Used {
        model,
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    });
    used.input += tokens("input");
    used.output += tokens("output");
    used.cache_read += tokens("cacheRead");
    used.cache_write += tokens("cacheWrite");
}
