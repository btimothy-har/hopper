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
and posts it if it is not there.

**A blueprint that is held answers at once,** since a Foreman may take long. The Job is at rest then.

**Known limits**

- An answer is not found when more than 4 MiB were written to the conversation after it, so an agent that is stopped or
  restarted within five seconds of it is told twice: with six pictures of 1.2 MB read on Claude Code right after the
  answer, then a restart, in 2 of 2. If that shows in use, the repair is to note where the conversation ended when the
  call was answered, and to read on from there.
- One of ten runs of the test `a_step_is_checked_inside_its_call` on omp failed, after 92 seconds. It was not seen again
  in 5 more, and it is not explained.
