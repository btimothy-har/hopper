---
status: active
areas: [crates/domain, crates/store]
---

## 4. Undoing an assignment checks the assignment, nothing else

Each assignment has a serial. Undoing one works only while that serial still stands. The ticket's last change time would
not do, since moving any other ticket in the queue changes it too.
