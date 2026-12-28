---
status: active
areas: [agents]
---

## 68. A Foreman's subagents may change files, each in a copy of its own

The owner said so: they can change and mutate files, but do not necessarily bring them back. By its prompt the Foreman
itself still changes none (decision 47).

- omp gets fixed settings for each role. `session.yml` holds for everybody, and `foreman.yml` is read after it. Both win
  over the person's own settings.
- What a Foreman's subagent changes stays in its copy. An Operator's comes back into the Operator's.
- A subagent gets a copy only when it is asked for. One without a copy works in the Foreman's folder, and what it writes
  stays there, as a stray edit of the Foreman's would (decision 47). Nothing refuses it (decision 125).
- omp loads the adapter afresh for a subagent in a copy, so what the main session was told is shared through the
  process. Otherwise Hopper's tools are missing there.
- omp's copy of a worktree is a repository without a remote. The adapter includes the real repository's settings in it,
  so that a subagent can push what is worth keeping.
