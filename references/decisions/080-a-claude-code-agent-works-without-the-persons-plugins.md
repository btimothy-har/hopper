---
status: active
areas: [agents/claude-code]
---

## 80. A Claude Code agent works without the person's plugins, and with a fixed list of tools

The trial on a real model showed agents that were offered the person's own plugins, a chart tool and notifications to
their phone. All of that costs room in every request and is of no use to an agent.

- **The person's plugins are off in Hopper's sessions and checks alone.** The recipe asks Claude Code which there are,
  each time it starts one, and turns those off in the settings of that one session. Nothing is uninstalled, and the
  person's own settings are not written.
- **A plugin that the repository turns on stays,** since it is part of how that project is worked on.
- **When the list cannot be read, the agent starts all the same.** It then has more in its prompt than it needs.
- **Built-in tools are named one by one,** so a tool that a new version adds stays out until somebody adds it here. No
  tool waits to be searched for: the list is short enough to be shown whole.
- **Tools of the plugins that Claude Code brings itself are refused by the adapter.** Claude Code does not list all of
  those plugins, so the settings cannot name them. Their names start with `cc-plugin-`.
