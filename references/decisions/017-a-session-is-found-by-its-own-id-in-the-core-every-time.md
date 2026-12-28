---
status: active
areas: [crates/host/src/terminals, crates/server]
---

## 17. A session is found by its own id, in the core, every time

The server never stores an address that Herdr's core gave out. Each terminal carries its owner and session id as labels,
and every call looks it up by them. An address that was reused after a restart can then never reach the wrong agent, and
a server that starts again finds its agents without a record of its own.
