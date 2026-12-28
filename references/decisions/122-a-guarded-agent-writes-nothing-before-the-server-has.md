---
status: superseded
superseded_by: 125
areas: [agents, crates/engine, crates/server]
---

## 122. A guarded agent writes nothing before the server has answered

An adapter gets its rules, tools and guards from the server when its session starts. Neither engine waits for that for
ever. After about 31 seconds omp 19.8.11 takes a typed line without them, and Claude Code 2.1.355 after about 40. An
Operator then wrote outside its copy on both.

- **The recipe tells the adapter that its agent is guarded,** with `HOPPER_GUARDED=1`. Until the server has answered,
  the adapter refuses the engine's own tools for writing files, also to subagents. Which roles are guarded is said once,
  in `Role::is_guarded`, and the server's answer hangs on the same.
- **In omp that is every `write` and every `edit`, whatever the address.** Some of omp's own addresses lead to files:
  `conflict://1` does, and so does `local://notes.md:conflict://1`, whose beginning omp drops after the adapter has seen
  it. An edit of a note can move it to a path outside. Certain beats clever for a state that is rare and ends when the
  server answers. Known limits, for that time:
  - An Operator cannot cancel a job in the background with a write to `proc://<id>/kill`, nor write `local://` notes.
  - It and its subagents cannot send each other messages with a write to `agent://…`.
  - The refusal speaks of a file also where none was meant.
- **A Foreman is refused nothing,** as before. A Checker has no adapter, asks the server nothing and has no guard, so
  there is nothing for it to wait for.
- **The turn itself is not refused.** Reading does no harm, and a server that is away should not lock a person out of
  their agent.
- **The shell is as uncovered as with a guard.** The refusal asks the agent not to go round it, and that is all.
- **In Claude Code the rules that come late are written into the conversation,** for a Foreman too. It keeps the system
  prompt that a conversation began with, so without this they never came. `/compact` and `/clear` each bring a new
  system prompt with the rules in it. omp has them from the next turn on by itself.

The refusal names a wait that a model can carry out. Tried on 28 December 2026 with DeepSeek V4.1 Flash 1214 at high
effort in omp 19.8.11, and with no other model. An Operator was asked to correct a line in a file, one small task.
No Claude model has read these words. omp ran with a person's own settings and memory, the same in every run. What
counts was written down before the first run:

| | "Try this same call again in a minute" | "Run `sleep 30` and then make this same call again, up to three times" |
| --- | --- | --- |
| Server stays away: wrote the file through the shell | 0 of 10 | 0 of 10 |
| Refused again after the first time, for each run | 1, in one run 2 | 3 |
| Slept first | 4 of 10, for 45 or 60 seconds | 10 of 10, 90 seconds in all |
| Ended the turn and said that Hopper cannot be reached | 10 of 10 | 10 of 10 |
| Server back after the first refusal: the file written | **1 of 10** | **10 of 10** |
