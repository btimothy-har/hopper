---
status: active
areas: [crates/server, crates/engine, agents]
---

## 29. A post is known by a mark in its text

The server mints the mark when it hands the post out, after its words were written. An adapter that finds the mark in a
turn knows that the post is in it, and one that finds it in an old conversation knows not to deliver it again. The
conversation is the record, so the adapter keeps none.
