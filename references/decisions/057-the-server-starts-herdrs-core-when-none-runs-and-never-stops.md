---
status: active
areas: [crates/host, crates/server]
---

## 57. The server starts Herdr's core when none runs, and never stops or restarts one

After a reboot nothing else starts the core, and the agents would wait for somebody to notice. A person's own terminals
live in the same core, so Hopper only ever runs `herdr-core server start`, which leaves a running core alone. Two of
those at once end with one core. The core starts with the environment of the person's login shell, since their later
terminals build on it. It gets a service of its own from the system, so stopping Hopper does not end it.

- It is started for an agent that starts, restarts or should be running. A server without such agents leaves a stopped
  core alone. With one, a core that a person stops is back within seconds: stop the agents first to keep it stopped.
- A core that is away for less than three seconds is being restarted by somebody, and is left to them.
- A core that runs and does not answer is not touched. That and a failed start show as the agent's state, with the
  reason, under Agents. The server goes on trying, and agents that were running go on by themselves once there is
  a core. One that was only being started has ended, and says why. It takes a click on Restart.
