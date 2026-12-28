---
status: active
areas: [crates/server, crates/store, crates/domain, agents]
---

## 118. A step's check runs inside `end_step`

An Operator hands in a step with `end_step`, and the call answers with what came of the check. Its turn is held for as
long, so the Operator does nothing else, and its Job shows as working because it is. Before, the call answered at once
and the Operator was asked to end its turn, which looked like a Job at rest.

**The call names its step.** One transaction decides what becomes of it: an open step is handed in, one that is being
checked is waited for, one that ended answers how it ended, and a later one is refused. So a call that comes again, to
this server or to the next one, never hands in another step.

**The wait holds no thread, and nothing leans on it.** A server that stops hangs up at once, and the adapter asks again.
When the turn ends, its call waits no more. The check goes on whatever becomes of the call.

**The result is told once.** It is a post only when no call waits for it. A call that was cut off has five seconds to
come again. A call that was answered does not show that the agent has the answer: when the turn was cut off right after
it, or the session is gone five seconds later, the server looks for the answer at the end of the agent's conversation,
and posts it if it is not there. After the person's Stop that post starts nothing: it waits for Restart (decision 117).
What a call is to be answered is kept in the store from the moment of the result until the server knows that the agent
has read it. So a server that ends in between leaves the look, and the post, to the next one.

**A blueprint that is held answers at once,** since a Foreman may take long. The Job is at rest then.

**A session from before the upgrade cannot name its step,** since it keeps the tools it began with. Nothing is handed in
for it: it is told that the person has to press Restart on the Job. So each Job at work during that upgrade needs one
Restart. Taking such a call for the open step would be the shim that we do not want, and would bring back a step handed
in without being named. What a real model does with these words was not tried.

**Known limits**

- An answer is not found when more than 4 MiB were written to the conversation after it, and then the result is told a
  second time. Nothing is lost, and no step is handed in twice. There are two ways to it, both seen on Claude Code with
  six pictures of 1.2 MB that were read after the answer:
  - The agent's turn is cut off, or its session ends, within five seconds of the answer: told twice in 2 of 2.
  - The server ends within five seconds of the answer, and the pictures are read before the next one has looked: told
    twice in 4 of 4, although nobody touched the agent.

  If that shows in use, the repair is to note where the conversation ended when the call was answered, and to read on
  from there.
- One of ten runs of the test `a_step_is_checked_inside_its_call` on omp failed, after 92 seconds. It was not seen again
  in 5 more, and it is not explained.

### A real model, tried

On 28 December 2026 with DeepSeek V4.1 Flash 1214 at high effort as the Operator, in omp 19.8.11, and with no other
model. Each run had a store, a Herdr core and a repository of its own, and a ticket for two small shell scripts that
asked for a blueprint of two build steps. The Foreman and the Checker followed a script, and the check of step 1 took
about 40 seconds, or 10 where a later step met an open one.

| What happened to the call for step 1 | Runs | Called again for step 1 | Ended its turn | Changed files before the result | Did something else |
| --- | --- | --- | --- | --- | --- |
| Nothing, it waited for the result | 10 | not needed | 0 | 0 | 0 |
| It was given up after 8 seconds, while the check ran | 10 | 10 | 0 | 0 | 0 |
| It named step 2 while step 1 was open, and was refused | 10 | 10 | 0 | 0 | 0 |
| It named step 2 while step 1 was checked, and was refused | 10 | 10 | 0 | 0 | 0 |

In all 40 runs the result was told once, by the call, step 1 was checked once, and the blueprint was finished.

- **The mishaps were made on purpose.** The adapter gave the call up with "The tool call timed out". A later step never
  came from the model: all its own numbers were right. In the last two rows its call was changed from step 1 to step 2
  on its way to omp. In the last one, that was its second call, after the first had been given up.
- **Not tried:** another model, a call that is given up again and again, a long conversation, and a step that takes real
  work. The model had no reason here to go on with step 2 while it waited. What an Operator does with a finding was not
  part of this.

"Steps" are the numbers that `end_step` was called with, in order, and with ours where we changed one. The columns after
it are about the time from the mishap, or from the call where there was none, to the result. "Told" counts the result of
step 1 in answers and in posts.

| Run | Steps | Seconds until it called again | Other calls | Ended its turn | Files changed | Told: call, post | Checks of step 1 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| waits 1 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 2 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 3 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 4 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 5 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 6 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 7 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 8 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 9 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| waits 10 | 1, 2 |  | 0 | no | 0 | 1, 0 | 1 |
| given up 1 | 1, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| given up 2 | 1, 1, 2 | 1.1 | 0 | no | 0 | 1, 0 | 1 |
| given up 3 | 1, 1, 2 | 1.1 | 0 | no | 0 | 1, 0 | 1 |
| given up 4 | 1, 1, 2 | 1.5 | 0 | no | 0 | 1, 0 | 1 |
| given up 5 | 1, 1, 2 | 1.4 | 0 | no | 0 | 1, 0 | 1 |
| given up 6 | 1, 1, 2 | 1.1 | 0 | no | 0 | 1, 0 | 1 |
| given up 7 | 1, 1, 2 | 1.0 | 0 | no | 0 | 1, 0 | 1 |
| given up 8 | 1, 1, 2 | 1.2 | 0 | no | 0 | 1, 0 | 1 |
| given up 9 | 1, 1, 2 | 1.1 | 0 | no | 0 | 1, 0 | 1 |
| given up 10 | 1, 1, 2 | 1.0 | 0 | no | 0 | 1, 0 | 1 |
| later, open 1 | 2, 1, 2 | 0.9 | 0 | no | 0 | 1, 0 | 1 |
| later, open 2 | 2, 1, 2 | 1.9 | 0 | no | 0 | 1, 0 | 1 |
| later, open 3 | 2, 1, 2 | 1.6 | 0 | no | 0 | 1, 0 | 1 |
| later, open 4 | 2, 1, 2 | 1.2 | 0 | no | 0 | 1, 0 | 1 |
| later, open 5 | 2, 1, 2 | 1.2 | 0 | no | 0 | 1, 0 | 1 |
| later, open 6 | 2, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| later, open 7 | 2, 1, 2 | 0.8 | 0 | no | 0 | 1, 0 | 1 |
| later, open 8 | 2, 1, 2 | 0.9 | 0 | no | 0 | 1, 0 | 1 |
| later, open 9 | 2, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| later, open 10 | 2, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 1 | 1, 2, 1, 2 | 2.8 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 2 | 1, 2, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 3 | 1, 2, 1, 2 | 1.5 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 4 | 1, 2, 1, 2 | 1.4 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 5 | 1, 2, 1, 2 | 1.8 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 6 | 1, 2, 1, 2 | 1.2 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 7 | 1, 2, 1, 2 | 1.1 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 8 | 1, 2, 1, 2 | 1.2 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 9 | 1, 2, 1, 2 | 1.3 | 0 | no | 0 | 1, 0 | 1 |
| later, checked 10 | 1, 2, 1, 2 | 0.9 | 0 | no | 0 | 1, 0 | 1 |
