---
status: active
areas: [crates/domain, crates/server, crates/store, web]
amends: [42, 117]
---

## 141. A Foreman whose program crashed is started again, for as long as it takes, and told

On 2 January 2027 a stray `pkill` ended every agent on the owner's machine. Hopper saw each end and told the Foreman,
which had been ended too, so nothing happened for 1 hour and 50 minutes. The owner: "perhaps for pkill - we only restart
foreman processes indefinitely. and when restarting we inform the foreman of the crash state and to check operators."

- **Only the Foreman.** It hears that an Operator ended, and starts it again with what it knows of the work. An
  Operator that is started blindly could repeat what ended it, which is why decision 42 left both down.
- **What counts is how the program ended:** an exit code that is no quitting, a signal, or a terminal that was lost.
  What starts an engine passes a signal on as a code, such as 143 for a kill and 129 for a window that was closed.
- **Quitting is 0 or 130,** and then it stays down. Tried with Claude Code 2.1.358 and omp 19.8.16, with `/exit`,
  Ctrl-C and Ctrl-D, at rest and in the middle of a turn. Both end with 0. Only omp ends with 130, when Ctrl-C is
  pressed once more while it leaves, and on the signal that Ctrl-C stands for. Each engine's session tests hold that a
  person's quitting is taken for that, since an update could bring another code.
- **It never gives up.** The first try is at once. The pauses after that are 5 and 15 seconds, then 1, 2 and 5 minutes,
  and 5 minutes for all that follow. After 10 minutes without an end they begin anew, and so they do when the person
  presses Restart. Weighed: to stop after some tries, which would bring back what this is against.
- **A start that fails** counts as a try, but only of a Foreman that had run. The first start of a new one is shown to
  whoever asked for it.
- **The person's Stop holds,** also while Hopper waits for the next try: the page offers Stop then, which it does for
  nobody else that does not run. So do Close and an inactive worksite (decisions 117 and 131).
- **A routine that is due waits** until the Foreman is there. Started by each routine, one that falls over would do so
  more often than its pauses allow.

### What it is told

A post in its direct line, counted like every other update: when and how its program ended, that a turn was cut off, and
to look at its Jobs. It is written when the new session first calls, in the same transaction, and not while the last one
is unread. So it is told once, also by a Foreman that falls over several times before it reads anything. What an agent
gets of where it stands, at each start, would have been the other place. That starts no turn, so a Foreman that was
killed alone would have sat there.

### Why it needs a table

The tries could live in the server, and a server that starts could begin its pauses anew. Two other things cannot:

- **That this one is to come back.** The store has only words for why an agent ended. A new server could not tell one
  that crashed from one that somebody quit, or whose first start failed.
- **When and how it ended,** until it was told.

Weighed: to leave the dead session open while Hopper waits, so that the next server finds its end again in the core.
Then a Foreman whose try had failed to start would stay down for good if the server restarted before the next one, which
is the very thing that this is against. The store would also say that it runs, and the key of a dead session would
count.

### When its terminal is lost

A signal can hit what started the engine. Then the terminal is gone, and nobody saw an end. Claude Code ran on for about
8 seconds after that, seen once, and two of them would have been in one conversation. Nothing leads from a lost terminal
to what ran in it. So the server notes what runs of each Foreman soon after it started, and ends that before the next
start.

**Known limits**

- In the first seconds after a start nothing is noted yet. When its terminal is lost then, the old engine ends when it
  sees that for itself.
- Operators whose terminal was lost go on by themselves as before (decision 42), and nothing is noted of theirs.
- What a killed engine had set running in sessions of its own can go on, as after any crash.
- Whoever ends a Foreman with a signal has it back at once, but for an interrupt (`SIGINT`), which counts as quitting.
  Stop is the way to keep it down.

### A real model, tried

Tried on 3 January 2027 with Claude Sonnet 5.6 at low effort, and with no other model: 4 runs on Claude Code 2.1.358
and 4 on omp 19.8.16. A Foreman and two Operators with a ticket each had been killed, and the person had stopped a third
Operator. The Foreman got its real prompt and tools, and the texts that Hopper had sent after such a kill with the
scripted engine. Recorded answers stood in for Hopper, and no Operator was behind them.

| What the Foreman did | Claude Code | omp |
| --- | --- | --- |
| Read its updates, then looked at its Jobs | 4 of 4 | 4 of 4 |
| Started both Operators again that had ended, each once | 4 of 4 | 4 of 4 |
| Left the one alone that the person had stopped | 4 of 4 | 4 of 4 |
| Told the person in `general`, unasked | 4 of 4 | 4 of 4 |

One of them, on omp, told the person that a restart had stopped all three, which was wrong for the one that they had
stopped themselves.

- **Not shown:** that these words alone do it. The news that each Operator ended says to start it again too, and came
  with them, as it does in Hopper.
- **Not tried:** another model, a long conversation, a turn of the Foreman's own that was cut off, so whether it checks
  what that had done, and an Operator that had ended with nothing left to do.
