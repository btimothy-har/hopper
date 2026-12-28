---
status: active
areas: [crates/engine, crates/server, crates/store]
---

## 35. A tool call has the session and its own id as its key

An engine sends a call again when the answer got lost, and the agent must not file two tickets by it. What a call writes
is kept with a key made of the session and the call's id, and the same key again answers with what was done. Posts that
`read_posts` hands out are kept with the call too, so a lost answer loses none of them. An edit has no key: it sets
whole values, so the second one changes nothing.
