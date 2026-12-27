---
status: active
areas: [crates/engine, crates/server]
---

## 95. A Foreman reaches an Operator with a message, and never cuts it off

A Foreman could restart a Job at any time. In a trial it wrote to an idle Operator and then restarted it, twice, which
cut off the turn that its message had begun. The Operator was then idle, and nobody heard of it. By the owner's decision
that tool is gone, since a message does most of what it was for.

- **A message steers an Operator that works and wakes one that is idle or whose turn failed.** Tests on both real
  engines hold it to that.
- **`reopen_job` starts one whose program ended,** in the same conversation and working copy. It is refused while the
  Operator runs.
- **One that hangs** is given up: closing the Job saves what was not committed as a patch, and the ticket goes to
  another one.
- **The person keeps Stop and Restart in the app.** Only a restart helps an Operator of omp that found no model. Claude
  Code takes no message after a Stop until somebody has typed (decision 77), so the person who stopped one starts it.
