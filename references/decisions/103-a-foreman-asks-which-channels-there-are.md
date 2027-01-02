---
status: superseded
areas: [crates/engine, crates/store]
superseded_by: 135
---

## 103. A Foreman asks which channels there are

A Foreman posts what is settled in the channel of its subject. It knew a channel's name only from a post that it had
read there, and lost it when its conversation was shortened. Then it posted in `general`. The owner chose a tool for the
Foreman alone, `list_channels`.

- **It gives names and nothing else.** A channel has nothing besides its name that says what it is for. What was said in
  it is in `read_posts`.
- **Archived ones are left out,** since they take no posts.
- **Its words say when to call it,** and that `general` is for what fits no other channel. When they said only what it
  does, 4 of 10 Foremen called it, in early runs whose folder names gave the subject away. When they said to call it
  and nothing of `general`, 20 of 20 did, and 10 of those still posted in `general`.
- **The refusal of an unknown name points to the tool.** An Operator never gets that refusal: it is told first that it
  talks in tickets. So the words need to fit a Foreman only.

### A real model, tried

Tried on 27 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model. Each run
had a store, a Herdr core and a repository of its own, with the Foreman's words of decisions 101 and 102. The worksite
had the channels `formats`, `general` and `releases`, all without a post. The person settled something at the terminal
and named no channel. The last column is ten more runs, on the program with all that main had by decision 102.

| What the Foreman did | Without the tool | With it | With it, on main |
| --- | --- | --- | --- |
| Settled what an export writes: posted in `formats`, once | 0 of 10 | 16 of 20 | 3 of 5 |
| Settled when to publish a version: posted in `releases`, once | 0 of 10 | 16 of 20 | 5 of 5 |
| Of both: posted in `general` alone | 19 of 20 | 5 of 40 | 2 of 10 |
| Of both: posted in no channel | 1 of 20 | 2 of 40 | 0 of 10 |
| Of both: posted twice | 0 of 20 | 1 of 40 | 0 of 10 |
| Of both: guessed a name | 0 of 20 | 0 of 40 | 0 of 10 |
| Settled a subject without a channel: posted in `general`, once | not tried | 10 of 10 | not tried |

The seven in `general` had seen the list. The prompt and the `post` tool name `general` first, and some Foremen gave
that as their reason. One of the two that posted in no channel posted in a ticket.
