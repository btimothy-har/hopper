---
status: active
areas: [crates/domain, crates/protocol, crates/store, crates/server, crates/engine, web]
supersedes: [103]
---

## 135. A channel says what belongs in it, and a Foreman asks which there are

A Foreman posts what is settled in the channel of its subject. It knew a channel's name only from a post that it had
read there, and lost it when its conversation was shortened. So it has a tool of its own, `list_channels`. It gave
names and nothing else, so a Foreman guessed the subject from the name. The owner asked for channels to be renamed and
described.

- **A description is one line of plain text,** at most 200 characters, and may be empty. Only the person writes it, as
  only the person opens, renames and archives a channel.
- **`list_channels` gives each open channel's name, and its description where there is one.** Archived ones are left
  out, since they take no posts.
- **Its words say when to call it,** that a description says what belongs in a channel, and that `general` is for what
  fits no other. That a Foreman has to be told to call it, and of `general`, was tried for decision 103.
- **A rename changes the name and nothing else.** Posts, summaries, routines and addresses point to the channel's id.
  Old posts keep the words `#old-name`. No agent is told: one that uses the old name is refused and pointed to
  `list_channels`, and an Operator never gets that refusal, since it talks in tickets.
- **`general` keeps its name,** since agents fall back on it. It can be described.
- **A name is one channel's in a worksite, archived ones included.** So an archived channel can be renamed, which frees
  its name.

**What else was weighed:** a description of several lines, or in Markdown. The person reads it on top of a channel,
where it should take little room, and a Foreman reads all of them before each post.

### A real model, tried

Tried on 2 January 2027 with Claude Sonnet 5.6 at low effort in Claude Code 2.1.358, and with no other model, 12 runs.
The worksite had the channels `atlas` (exports), `harbour` (versions), `lantern` (sign-in) and `general`. The person
settled something and named no channel. Only the descriptions that `list_channels` gave differed between the two sides.

| What the Foreman did | Without descriptions | With them |
| --- | --- | --- |
| Settled what an export writes: posted in `atlas`, once | 0 of 3 | 3 of 3 |
| Settled when to publish a version: posted in `harbour`, once | 0 of 3 | 3 of 3 |
| Of both: posted in `general` alone | 6 of 6 | 0 of 6 |

Every run called `list_channels` before it posted, and none guessed a name.

These were not whole sessions. Each run had the Foreman's prompt and the words of its tools as Hopper gives them, with a
stand-in that answered the calls, and no server, repository, terminal, shell or file tool, and no memory or settings of
the person. So it shows what the descriptions do to the choice of a channel, and not how often a Foreman at work posts.
