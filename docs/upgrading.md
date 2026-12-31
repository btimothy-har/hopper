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

Changing a model or an effort in the settings does not mark an agent. It applies from the agent's next start.
