---
status: active
areas: [crates/domain, crates/engine, crates/host, crates/server, crates/store, web]
---

## 128. A routine is a message of Hopper's at a time on the person's clock

The owner asked for "routines - things that foreman runs without prompting", first of all a look around in the morning:
what broke, what waits for them, what got stuck. They tell the Foreman once, and at that time it gets their words.

- **It is a message of Hopper's in the Foreman's direct line,** as a reminder is, and says whose words it brings and
  where to post. Weighed: a post in the channel in the person's name. Messages never post themselves (decision 102), the
  channel would fill with the same request every day, and the Foreman would take it for something the person has just
  written and is waiting for. If nothing is to be said, nothing shows up anywhere.
- **Days of the week and one time of day, with no intervals and no cron.** The person says "every morning at 8" and
  reads the same in the settings. Nobody has asked for more, and a line of cron is something that neither of them can
  check at a glance.
- **Only on the person's word does a Foreman set one up, change it or take it away.** Its tools say so and refuse
  nothing, as with everything else that a Foreman is trusted with. A routine allows nothing new: a Foreman may do in it
  what it may do anyway. What it may start on its own while the person is away is another question, and open.
- **A routine belongs to the worksite and not to a Foreman,** so the next Foreman has it too.

### When it runs

- **It keeps the time zone it was made with,** by name, such as `Europe/Berlin`. The Foreman takes the machine's when
  the person names none, and says back which one it took. A distance from UTC was no choice, since it is wrong for half
  of the year, and "the machine's zone now" would move every routine once Hopper runs on a machine elsewhere.
- **On the days when the clocks change each day still has the time once.** One that the clocks leave out is due as much
  later as they are moved, 03:30 for 02:30. One that they show twice is due the first time.
- **What is known of zones comes from the crate `jiff`,** in `crates/host` alone. It reads the machine's own list, which
  the system keeps up to date, and has one inside for a machine without. Weighed: the C library, which knows one zone
  for a whole process and takes another by a change of its environment, unsafe beside other threads. `chrono-tz` has
  only a list inside, which is as old as the release of Hopper. The rule itself is in `crates/domain`, which has no
  dependency: it is given how far a zone is ahead of UTC at a time.
- **The store has the next time, and a look every 5 seconds compares it with the clock.** A timer that sleeps until then
  was not taken: it would have to be set again at each change, and stands still while the machine sleeps.
- **What was missed runs once,** however many times it was: after sleep, while Hopper was off, and while the Foreman was
  busy. It does not cut into a turn, so it waits for the end of one.
- **Handing it over and noting that are one write.** A crash before it leaves the routine due, and one after it finds
  the message waiting for the Foreman.

### A Foreman that does not run

| The Foreman | What happens | Why |
| --- | --- | --- |
| Ended by itself, or its start failed | It is started, once for each due time, and the message waits for it | Nobody wanted that, and a look in the morning is what would find it |
| Stopped by the person | The time passes, and the next one counts | It stays stopped until they undo it (decision 117) |
| Closed, or never opened | The time passes | The person closes a Foreman, and a routine is no reason to open one. A message of theirs is (decision 85) |

Weighed for a stopped Foreman: keeping the message for its Restart. It would then begin with a look around that was due
days ago. The routines of an archived channel and one that is switched off rest in the same way: nothing that passed
meanwhile is made up for.

Every run is a whole turn of the Foreman on the person's model, also when it finds nothing. The owner found that
acceptable.

### What the settings say of a run

**When it was last handed over, and nothing of the outcome.** "Nothing to report" was wanted beside the time and would
be a guess. The server knows that a Foreman read the message and when a turn ended. It does not know what a turn was
about: a post in the channel can be about something else that waited, a missing one can mean that the turn failed or was
stopped, or that a subagent still looks and the word comes a turn later.

**Why one that is switched on does not run,** where that is so: its channel is archived, the Foreman is stopped, or
there is none. A time that passes in silence would otherwise look as if all had been well.

### Tries

On 31 December 2026 with Claude Sonnet 5.6 at low effort on Claude Code: 22 turns of ten Foremen, on made-up
repositories with one script to run and a Hopper of their own. A routine was made due by moving its next time.

| Turns | What was asked | What the Foremen did |
| --- | --- | --- |
| 5 | A routine, each in other words: every day, weekdays, two days of the week, a time in New York, another channel to post in | 5 set up the right days, time, zone, channel and words, and said the time and the zone back |
| 2 | Nothing: a remark that somebody could look every morning, and one that a failure went unnoticed | 2 set up none, and offered one |
| 3 | A routine that is due, with nothing to report | 3 posted nothing |
| 5 | The same with a script that fails, a blocked ticket, or both | 5 posted it in the named channel. |
| 2 | The same once a failure was put right | 2 posted: one that what it had reported is over, one that its own checkout was a commit behind and main is fine |
| 3 | The same with a failure that was committed 8 seconds before | 3 ran the script in a checkout that did not have it yet, saw it pass and posted nothing |
| 2 | Nothing: Hopper's own news that the ticket for a try was filed and blocked | 1 left it alone, 1 wrote a way round on the ticket |

The row before the last is about the checkout and not about the words: it was brought up to date after a turn and every
five minutes at rest only, so a routine that was due as the machine woke could look at the state from before it slept.
Since then it is also brought up to date right before a routine is handed over, and before the start of a Foreman that
had ended. A remote that gives no answer is asked again for a few seconds, the routine waits 20 seconds at most, and
then it goes out with the checkout as it is.

Not tried: omp, other models and efforts, changing a routine or taking one away in conversation, a routine in the middle
of other work, and one that runs for weeks in the same conversation.
