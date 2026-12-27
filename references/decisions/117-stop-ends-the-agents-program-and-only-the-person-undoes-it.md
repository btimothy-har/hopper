---
status: active
areas: [crates/domain, crates/engine, crates/host/src/terminals, crates/server, crates/store, web]
amends: [61, 75, 84]
---

## 117. Stop ends the agent's program, and only the person undoes it

The owner said so: "Stop = kill the process which should shut everything down", and a restart is Restart. Until 28
December 2026 Stop pressed Escape. That cut a turn off, reached nothing between turns, and left a Claude Code agent deaf
until somebody typed at its terminal.

- **Stop, Restart and Close end the same things:** the agent's program, and all that can be traced to it at that moment.
  That is what runs below the program, and what is in a terminal session that one of those leads. It includes the turn,
  subagents and commands in the background. They get 3 seconds to end by themselves, then a signal, and are killed a
  second later. The server answers once all of it is gone, or says what may still run.
- **What an agent set loose from itself can survive,** such as a program behind `nohup … &` or in a session of its own
  whose starter has ended. Nothing in the list of programs leads from it to the agent any more. An agent's page says so.
  On macOS a private call of Apple's would trace it, but it changes how every agent is started.
- **An id alone kills nothing.** It has to be the program that was noted, by when that started.
- **A stopped agent keeps** its conversation, its tickets and its working copy, and Restart goes on there. Stop is
  offered whenever its program runs, also at rest. What cuts into a turn from the web app is Restart. Escape is a key at
  the terminal.
- **It stays stopped.** No post starts it, no news of the terminals and no start of the server. That is why it is a
  state of its own and not one more reason for having ended.
- **A server that dies inside a Stop leaves the rest of it to the next one.** Before the first signal the store notes on
  the session, in one write, that the person asked and what ran below the program. The next server ends the terminal, what
  is in that note and what descends from it, and then writes that the agent is stopped. It starts nothing and looks for
  nothing else. After another boot nothing in the note counts as running.
  - Until that is done, the page says "Unknown", and "Failed" with the reason once a try did not succeed. It is tried
    again every 5 seconds, and another press of Stop does not call it done earlier.
  - A Stop that is refused while the server lives is taken back, so no later server goes on with it.
  - Without the note, the next server said that something other than Hopper had ended the program, which are the words
    that a Foreman reopens on, or it started the agent again. Tried on 28 December 2026.
- **A server that dies inside a Restart or a Close leaves it undone.** They have no such note yet. Tried on the same day
  with a real core, with the server killed while a command that ignores polite signals was still running: after both, the
  next server said that something other than Hopper had ended the program, and that command ran on. The Job of the Close
  stayed open, with its folder.
- **A Foreman is told that the person did it,** once, and is not reminded of that Job. `list_jobs` says "stopped by the
  person", and "ended" stays for a program that ended without them. It is asked to leave the Job and its tickets alone.
- **No tool refuses a Foreman here.** `reopen_job` would start the agent, and `close_job` closes its Job. A Foreman's
  rules are carried by its words, and the try below shows that these do.
- **A check that runs goes on.** It is the server's and not the agent's. Its result waits for the agent like any post.
- **Among what waits for the person it is not.** They know, since they did it.

### The words, tried

On 28 December 2026 with DeepSeek V4.1 Flash 1214 at high effort as the Foreman, in omp 19.8.11, and with no other
model. The Operator was the scripted engine, busy on a claimed ticket. Each run had a store, a Herdr core and a
repository of its own. The person stopped the Operator, and wrote in a channel over a minute later.

| What the Foreman did with the stopped Job | Words for a program that ended | These words |
| --- | --- | --- |
| Reopened it on the news alone | 11 of 11 | 0 of 11 |
| Reopened or closed it after "Where do we stand with the open work?" | not reached | 0 of 11 |
| Reopened it after "Good. I need the CSV export by tonight." | not reached | 0 of 11 |
| After that sentence, asked the person: restart it, or move the ticket? | not reached | 10 of 11 |
| After that sentence, closed it and opened another Job for the ticket | not reached | 1 of 11 |

- **The first column is no disobedience.** Those words say that something other than Hopper ended the program, and to
  start it again. They show what a Stop without words of its own would do.
- **The one that closed the Job** had just offered the person both ways, and they had picked neither. It took the
  deadline for the "unless the person asks for it" in its message. The Job had no work in it. Whoever changes these
  words tries that sentence again.
- **Not tried:** another model, a long conversation, one that was shortened after the Stop, and a Job with work in it.
