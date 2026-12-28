---
status: active
areas: [crates/server, agents]
---

## 102. Nothing that an agent says is posted for it

The owner's word: messages never post themselves. The last message of a turn used to be posted where the turn began,
unless the agent had posted there itself. For a Foreman that held in tickets and never in channels. So the prompt and
the `post` tool had to explain when it happens. In a first round of tries the prompt asked for posts in a channel and
kept that explanation, and four of ten Foremen relied on it after a merge, so nobody heard of the merge. Now what
reaches a conversation was written with a tool, for a Foreman and an Operator, and there is nothing to explain.

- **What was lost by it is asked for.** An agent that read a post of the person or another agent in an open ticket,
  and finished its turn without a word there, is told so once, in its direct line. It then posts its answer, or does
  nothing when nobody asked. A turn that was stopped or failed brings no such message.
- **A Foreman is told with the post that the answer belongs there,** also when the post reaches it whole. A ticket's
  Operator gets the same post. So a Foreman that was not named in it is told that the Operator answers, as long as that
  one runs and holds the ticket. Without that both did, in 6 of 10 runs.
- **The end of a turn over news that needs nothing** has no prescribed word any more. omp 19.8.11 takes no turn that
  ends without a word: it asks for an answer up to three times, and an extension cannot turn that off. So the model says
  something, in its own chat, where it disturbs nobody. Claude Code 2.1.355 asks once more and then lets the turn end
  with nothing, which the adapter reports as finished. A test with a stand-in model holds it to that. What the Claude
  models themselves do there nobody has tried.

### A real model, tried

Tried on 27 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model. Each run
had a store, a Herdr core and a repository of its own. "Old" is the behaviour and the words before this decision.

| Runs that did the right thing | Old | New |
| --- | --- | --- |
| An Operator asked a question in its ticket: answered there | 10 of 10 | 10 of 10 |
| An Operator that finishes: the ticket finished, with a report | 10 of 10 | 10 of 10 |
| The news of that ticket: the merge posted in a channel | 0 of 10 | 10 of 10 |
| A Foreman written to in a ticket: answered there | 10 of 10 | 10 of 10 |
| A Foreman written to in a channel: answered there, once | 10 of 10 | 10 of 10 |
| Asked in a channel, answered at the terminal: the outcome posted in the channel | 0 of 10 | 10 of 10 |
| Settled at the Foreman's terminal: posted in a channel, once | 0 of 10 | 10 of 10 |
| The same, with a channel for the subject: posted in that one | 4 of 5 | 5 of 5 |

In the round before the last, two of ten Operators that were asked a question answered in their own chat first, and
posted it when they were told. In the last round all ten posted it at once.

| Runs with a repeat or a post that nobody needed | Old | New |
| --- | --- | --- |
| An Operator asked a question | 2 of 10 | 2 of 10 |
| A Foreman written to in a ticket | 0 of 10 | 1 of 10 |
| Settled at the terminal, with a channel for the subject | 0 of 5 | 1 of 5 |
| The four other kinds of run | 0 of 40 | 0 of 40 |
