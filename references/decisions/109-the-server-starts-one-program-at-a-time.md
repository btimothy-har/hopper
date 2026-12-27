---
status: active
areas: [crates/host, crates/server]
amended_by: [119]
---

## 109. The server starts one program at a time

A test of the runner failed on macOS now and then: a shell that printed one word took 2 seconds to answer. It had waited
for a program of another test.

- **Why:** macOS opens a pipe and marks it as not to be inherited in a second step. A program that another thread starts
  in between keeps the pipe open for as long as it runs. The runner reads what a program prints until its pipe closes,
  so the answer waits for a program that has nothing to do with it, or counts as timed out. The pipe by which a leash
  notices the server's end can be held in the same way. Linux does both in one step.
- **So starts take turns.** A lock in `crates/host/src/run.rs` is held while a program starts, its pipes included, and
  nothing else: no reading, no waiting for an end. What ran side by side still does. A program that the server starts in
  any other way would not be covered, so there is none.
- **Measured on 28 December 2026,** on a Mac with 18 processors:
  - The two tests that stood in one file failed like this in 1 of 540 runs, after 2.1 seconds. The one test alone, with
    all processors busy, never did in 3,648 runs.
  - In a small program, 75 of 2 million pipes were held by one of 480 programs that started beside them, and none of 4
    million with the lock.
  - A start holds the lock for 1 to 2.5 milliseconds, and for up to 5.5 beside other tests. Of 96 starts at once, the
    last waited 86 milliseconds for its turn.
- **A start that hangs loses its turn after two seconds.** It goes into the program's folder and loads the program, and
  the system may not answer there, as with a network disk that is gone. Without a limit that one start would keep every
  git command, check and agent of every worksite waiting. So the next start takes the turn over, and those after it take
  turns with that one: all of them together wait two seconds once. The start that hangs has its pipes marked by then, so
  nobody can inherit them. The old fault could only come back where a start hangs between the two steps themselves. A
  set-up command or a fetch runs outside a turn.
- **Why not have each new program close what is not its own:** that holds as well (none of 3 million), and it would
  cover what the lock does not. But it is code between fork and exec, where little is allowed and a mistake hangs a
  start.
- **Connections are not covered.** The server accepts them outside the runner, and macOS has the same two steps there.
