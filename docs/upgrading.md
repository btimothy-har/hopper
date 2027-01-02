# Upgrading

`hopper upgrade` downloads the newest release and installs it. Your agents go on working while it does.

## Agents that still run the old version

An agent keeps the version it was started with. After an upgrade, one that was already running goes on with the old one
until you restart it, even if it sat idle the whole time.

You only need to restart an agent when the upgrade changed something it uses, and Hopper tells you which those are:

- `hopper upgrade` names them when it is done.
- The web app marks them, in the list of agents and on their page: "Started before the last upgrade. Restart it to get
  the new version." Nothing is wrong with such an agent, and it keeps working.

**Restart** is on the agent's page. The agent carries on with the same conversation, but whatever it is doing at that
moment is cut off, so pick a good time. Hopper never restarts an agent by itself.

A Foreman on Claude Code takes longer with one thing. When an upgrade changed its instructions, it takes them up only
after you have restarted it and its conversation has then been summed up, which happens by itself. If you want the new
instructions at once, type `/compact` in its terminal after the restart. Its page shows how to open that terminal.

Changing a model or an effort in the settings does not mark an agent. It applies from the agent's next start.
