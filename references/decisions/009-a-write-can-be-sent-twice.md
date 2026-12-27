---
status: active
areas: [crates/protocol, crates/store]
---

## 9. A write can be sent twice

A client may give a post or a new ticket a key of its own. Sending the same key again answers with what was written the
first time, so a client that lost the answer, for example because the server was killed, can always send again.
