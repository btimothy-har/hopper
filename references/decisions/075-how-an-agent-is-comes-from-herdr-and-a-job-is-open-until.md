---
status: active
areas: [crates/server, crates/host/src/terminals]
amended_by: [117]
---

## 75. How an agent is comes from Herdr, and a Job is open until it is closed

The owner said so. Ending a start because its engine has not called for a while would be a guess from the time that has
passed, and its program may still run.

- **No clock ends an agent or calls it failed.** One whose engine has not called yet is `starting`, and shows since
  when, until it calls or its program ends.
- **Only closing gives back what a Job holds** (decision 40). One whose program ended is still open.
- **The line that counts a Foreman's updates also counts its Jobs:** "4 updates: 1 finished, 3 new messages. Jobs: 2
  working, 1 idle, 1 blocked, 1 stopped". One whose program ended counts as stopped there, and as ended in the lists. It
  has no names: `list_jobs` says who, and `read_screen` shows one.
- The words are Herdr's: working, idle, blocked and error. Its done counts as idle, since both mean that a turn is over.
  Hopper adds starting and ended. When Herdr cannot be reached, a Job "cannot be seen". `list_jobs` and what an agent
  hears after a compaction use the same words.
- A change of status alone sends no line. What decision 61 tells is told as before.
