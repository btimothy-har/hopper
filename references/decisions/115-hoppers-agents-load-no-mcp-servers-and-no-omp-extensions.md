---
status: active
areas: [agents]
---

## 115. Hopper's agents load no MCP servers and no omp extensions

By the owner's decision, for now. Skills, rules, sign-ins and models stay the person's, beside Hopper's own skills and
rules.

- **Why:** both can open a dialog that waits for ever, and no setting limits it. Nobody is at an agent's terminal.
- **How:** omp starts with `--no-extensions`, which leaves Hopper's adapter alone to load, and with
  `mcp.allowedServers` set to a name that no server has. Claude Code starts with `--strict-mcp-config` (decision 77).
- **Not settled:** they are meant to be allowed later, and how is open.
