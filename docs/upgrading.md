# Upgrading

`hopper upgrade` downloads the newest release and installs it. Your agents go on while it does.

## Agents that still run the old version

An agent keeps what it was started with until it starts again, also one that did nothing the whole time. When an
upgrade changed something of that, a fix there reaches a running agent with its Restart alone.

- The upgrade ends by naming those agents.
- The web app says of each, in the list of agents and on its page: "Started before the last upgrade. Restart it to get
  the new version." It is no fault, and the agent goes on working.
- **Restart** is on the agent's page. It goes on with the same conversation, and a turn that runs then is cut off, so
  pick a moment that suits you.

Only an agent that a Restart would give something new is named. Hopper restarts none by itself. A model or an effort
that you changed in the settings counts from the next start as well, and does not mark an agent.
