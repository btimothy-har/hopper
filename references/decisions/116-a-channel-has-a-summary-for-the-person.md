---
status: superseded
areas: [crates/domain, crates/protocol, crates/server, crates/store]
superseded_by: 127
---

## 116. A channel has a summary for the person, written by a run of its own

The owner wants to see on top of a channel what it is about when they come back to it: "it needs to have something like
recap/context/decided/waits". The summary that Foremen read (decision 91) has other readers and stands for old posts
only, so this one is a run of its own, with its own instruction and its own tables. Nobody but the person reads it.

- **Four parts:** `context` in one sentence, what is `waiting` on the person, a `recap` of the newest stretch in at most
  6 points, and what was `decided` and still holds in at most 12. A line has at most 120 characters, and each point
  names the one post that it rests on. `waiting` has no limit, since a cut would hide something that waits.
- **When:** once a channel has 15 posts, whoever wrote them, something is new since the last summary, and nobody has
  posted for three minutes. How far the person has read plays no part.
- **One thread watches all channels.** The store says which one is due, or when the next one will be, so there is no
  timer for each. It looks again after every change and when that time comes. Runs go one after another. After an
  upgrade each open channel with 15 posts is due at once, so the first start costs at least one run for each.
- **Written anew each time** from the last one and the posts after it, the newest included. One run reads 60,000
  characters of posts at most, so a longer past takes several, the oldest first.
- **"As of" is when the posts were read,** not when the model was done. A post that comes in during the run is then
  counted as one since, and is not older than a summary that does not have it.
- **Who writes it:** the engine that works as the Foreman there, on the model for summaries (decision 99), with no tool
  and no folder, in five minutes at most. The log says for each run what it used.
- **The form is asked for twice and checked once more:** by a JSON schema with the limits in it, and in words at the end
  of the instruction, which asks for lines under 100 characters. The store checks each answer when it writes it, so an
  unchecked one cannot be kept. The order within a part is the server's, by the number of the post.
- **One fault throws the whole answer away,** such as a line that is too long or a post that is not in the channel.
  Dropping only the point that has it could make something that waits vanish without a word.
- **When a run fails,** the last good summary stays with its time. The run is made once more after ten minutes, and
  then not until somebody posts. A restart of the server allows it again.
- **An archived channel keeps its last one** and gets no other until it is back.

Tried on 28 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model: eight
made-up channels with a key by hand, 53 runs with the first words of the instruction and 53 with the present ones.

| Over 53 runs, in which 137 things waited | First words | Present words |
| --- | --- | --- |
| Missing from `waiting` | 13, in 12 runs | 0 |
| Listed there and does not wait | 0 | 1 |
| Points there with the wrong post | 12 | 3 |
| Answers thrown away | 0 | 0 |

The first words lost a question once a part of it was answered. The present ones say that the rest goes on waiting. They
were written after two of the channels had shown the fault. A ninth channel with half answers of other kinds was then
run eight times with nothing changed after it: none of the 40 things that waited was missing, and nothing else was
listed. A run read about 6,400 tokens and wrote about 9,700, mostly thinking, in 35 seconds. The channels, each run and
what was not tried were in `crates/hopper/examples/summary-tries`, which went with decision 127.
