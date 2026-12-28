---
status: active
areas: [crates/host]
---

## 18. Every engine starts through a launcher

The launcher gives the engine a session without a controlling terminal, so a program that asks for a password on
`/dev/tty` fails at once instead of waiting for ever. It keeps only the environment that Hopper set, and it ends the
engine's leftover children when the engine ends.
