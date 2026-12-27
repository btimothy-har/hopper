---
status: active
areas: [crates/engine/prompts, agents]
---

## 94. A Foreman has a prompt of its own, in the place of the engine's

An engine's own prompt is for somebody who writes code, and a Foreman does not. By the owner's decision Hopper's text
replaces it, the same on every engine. Operators keep their engine's prompt.

- **omp** takes it as `--system-prompt-template`. A tail in omp's own folder brings back what omp's prompt lists: the
  skills, the repository's rules, the addresses that its tools open and the commands. omp adds a few lines at the end
  that nothing takes out, such as "each response must advance the task".
- **Claude Code** has it put in place by the adapter's hook, and keeps one line of its own that says what it is. With
  `--system-prompt-file` 2.1.355 never runs that hook, which also adds the standing rules, and they would be lost.
- **The server sends only what it alone knows:** the standing rules, and that a checkout has only some folders.
- **How to merge and how to publish are skills,** read when they are needed.
