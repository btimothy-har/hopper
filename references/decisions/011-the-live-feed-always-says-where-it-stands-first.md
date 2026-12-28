---
status: active
areas: [crates/server, crates/protocol, web]
---

## 11. The live feed always says where it stands first

Every connection starts with `ready` or `resync`, each with a cursor. A client that waits for it before reading its data
cannot miss a change in between. A page may also send the cursor as `?after=`, because a script cannot set the header.
