---
status: active
areas: [crates/server, crates/engine]
amended_by: [134]
---

## 74. A server can hold several engines, and an agent stays with the one it began on

The owner chose a setting per role with an override per worksite. The Checker is set the same way as the other two.

- **`engines` and `worksite_engines` in the settings name them.** What nobody set is done by the first engine, so
  nothing changes for a person who sets nothing. A change counts from the next agent or check on (decision 78).
- **Each session records its engine.** An agent with a conversation goes on with the engine that has it, since no other
  can read it. A changed setting counts for agents that have not begun one. The transcript is read by that engine too.
- **Sessions from before this get the first engine's name** when the new server starts, once, and keep it.
- **An engine is asked whether it can work before each session and each check,** not once per server. So signing in or
  installing it helps without a restart, and one that is gone stops only what needs it.
- **A name that this Hopper does not have is a fault of the agent that needs it,** not of the whole server, which would
  otherwise not start over one worksite's setting. The message lists the names there are.
