---
status: active
areas: [crates/host/src/git]
---

## 31. A working copy gets its branch last

A copy is checked out on no branch, the repository's set-up command runs in it, and only then does the branch start. A
branch that nobody works on stays for 30 days (decision 73), so one made earlier would stay behind after every failed
set-up. The command runs in `/bin/sh` with the environment of the person's login shell, and has ten minutes.
