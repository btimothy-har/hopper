---
status: active
areas: [crates/domain]
---

## 1. Rules are pure functions

Every rule about tickets, the scratchpad and identities lives in `crates/domain` and takes everything it needs as
arguments, the time included. The store loads facts, asks the rule, and writes what it answers in the same transaction.
So a rule is tested without a server.
