---
status: active
areas: [crates/domain, crates/protocol]
---

## 2. Callers name the action, not the state they expect

A request says `claim` or `release`. It never says "the ticket is claimed, and here is a note", because the ticket may
have moved since. Otherwise a note written on a ticket that was just released could claim it for whoever wrote it.
