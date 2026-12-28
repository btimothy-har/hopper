---
status: active
areas: [crates/server, crates/store]
---

## 27. Backups are made at the start and looked at every hour

There is one for each UTC day, and seven are kept. An old one goes only after today's is written, so a full disk never
costs a good backup. `hopper restore` works on a stopped server and keeps the store it replaces.
