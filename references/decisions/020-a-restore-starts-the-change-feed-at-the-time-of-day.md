---
status: active
areas: [crates/store]
---

## 20. A restore starts the change feed at the time of day

A client may hold a cursor from after the backup, and it must not look valid again. The newest cursor cannot always be
read, since a broken store is one reason to restore. So the sequence jumps to the time in milliseconds, which is past
any id there ever was. Everybody signs in again after a restore, or a sign-in that was ended would come back.
