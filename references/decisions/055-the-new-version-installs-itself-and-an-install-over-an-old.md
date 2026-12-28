---
status: active
areas: [crates/hopper]
---

## 55. The new version installs itself, and an install over an old one is the upgrade

Only the new version knows what the new store looks like, so it does the work and there is one command to get right. It
stops the server, copies the store's files, brings the store up to date, swaps the program in one step and waits until
the server answers. If anything fails on the way, the old program, its service and the copied files come back. They are
the very same bytes, so nobody has to sign in again. A restored daily backup ends every sign-in, since it may be old.
