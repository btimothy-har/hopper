---
status: active
areas: [crates/server]
amended_by: [141]
---

## 42. An agent whose terminal was lost goes on by itself

After a restart of the machine nobody should have to start ten agents by hand, and none of them did anything wrong. An
agent whose own program ended or was killed stays ended until a person restarts it: it could end again at once, for
ever. Its Foreman can too (decision 95). Both go on with the same conversation. When the engine no longer has it, the
agent starts a new one, because what it was told is still in Hopper.
