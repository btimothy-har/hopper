---
status: active
areas: [crates/server]
---

## 46. Tool calls that start or end programs wait for each other

A session sends a call again when the answer got lost, also while the first one is still at work. Writes to the store
carry a key made of the call. Opening, reopening and closing a Job cannot be undone with a transaction, so the server
keeps their last 200 answers in memory, and a call that comes again waits for the first. After a restart of the server
the rules have to do: the name is taken, or the Job is closed.
