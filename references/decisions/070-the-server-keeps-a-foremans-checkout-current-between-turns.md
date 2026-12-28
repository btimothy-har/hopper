---
status: active
areas: [crates/server, crates/host/src/git]
---

## 70. The server keeps a Foreman's checkout current between turns

Leaving it to the Foreman would not do: a reset discards what is there, and a model has to remember it.

- The server fetches after each turn and every five minutes, and moves the checkout to the default branch. It does so
  only while the agent is at rest, and omp is not while a subagent runs. The one gap: omp says that it rests when a
  person interrupts its wait for a subagent.
- A checkout with files that are not committed, or with commits that are not on the default branch, stays as it is. The
  Foreman is told so once, among its other updates, until it is current again.
- Nothing is ever discarded, not even a file that git ignores.
- A remote that cannot be reached is asked once and again the next time, and nobody is told. Whoever starts then is told
  (decision 69).
- Nothing else that reaches for the remote ends an agent while it is away. The branch of a Job that closes stays, since
  nobody can say whether it has landed. The clean-up of old branches goes by the default branch as it was fetched last,
  or leaves a branch for the next time where there is no record of it. Pushing and opening a pull request are commands
  of the agent's own: they fail in its terminal, and it goes on.
