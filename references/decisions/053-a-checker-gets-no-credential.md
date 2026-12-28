---
status: active
areas: [crates/server, crates/host/src/git]
---

## 53. A checker gets no credential

A check is one question to the engine whose answer comes back to the server, so it needs none, and there is nothing that
an agent could use to post a verdict. It works in the Job's own copy, where the tests can run without another set-up.
The Operator waits meanwhile, in the call that handed the step in, and that call answers with the result. The result is
a post only when no call waits for it (decision 118).

No guard holds a checker back. It may read outside the copy, since code only works in context, and it may change files
in it to show that something does not hold. When it is done, however it ended, the server puts the files back as they
were when the step was ended, and the verdict counts. A server that was killed in the middle does so before it checks
again. If they cannot be put back, the blueprint is held.

Git can do that for the files it would show, and for nothing else. Ignored files, commits and what is outside the copy
stay as the checker left them, so its message asks it to leave those alone. What an Operator changes during a check is
undone too, because nobody can tell whose change it was, and `end_step` says so.
