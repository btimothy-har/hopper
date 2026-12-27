---
status: active
areas: [crates/host, crates/server]
---

## 104. An agent's environment is handed to its launcher, and Herdr's core never gets it

Herdr's core writes what a terminal was started with to its state and keeps it there for as long as the terminal is
listed. That was the whole environment of the person's login shell, with every key in it, and the session's own key.
The owner chose that the launcher (decision 18) fetches the environment from the server instead.

- **The core gets the path of a socket and nothing else.** The socket is new for each start, in a folder that only the
  person can open. It is in `/tmp` when the path of the usual folder for temporary files is too long for a socket. It
  answers one time and is then removed, so the path is worth nothing afterwards.
- **It is needed for a moment only.** The core never runs a terminal's command a second time: programs go on when it is
  restarted or killed, and have ended when it is stopped. So agents outlive the server as before.
- **Without the environment no engine starts.** The launcher says so in the terminal, and that the agent has to be
  restarted. A server that is killed in that moment leaves a folder `hopper-env-…` with a dead socket among the
  temporary files, and no value in it.
- **The shell is asked afresh whenever an engine is to run:** for the start of an agent, for a check and for a summary.
  Nothing keeps what an agent had before: the person's shell changes, and an agent that is started again is meant to get
  that. A shell that does not answer fails the start. Every start takes as long as the shell's files do: with a
  `sleep 2` in them, 2.2 seconds instead of 0.2. What runs no engine, such as the list of models, takes the shell's last
  answer.
- **A program of the same person could ask first.** The agent would then fail to start. Such a program can look into
  that person's processes anyway.
