---
status: active
areas: [crates/domain, crates/store]
---

## 49. A Blueprint is one value, and every change makes a new one

The rules take a whole blueprint and answer with the next one. The store keeps it as one JSON document beside the
columns it searches by, as it keeps changes for the feed. Nothing reads or writes a part of a blueprint by itself, so
tables for steps, criteria and items would only add ways for them to disagree. The open step is the first that has not
ended, and is never written down.
