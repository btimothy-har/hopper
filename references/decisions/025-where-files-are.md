---
status: active
areas: [crates/server]
---

## 25. Where files are

The key and `settings.json` are in `~/.config/hopper`. The store, its backups, the logs, the lock and the address of the
running server are in `~/.local/state/hopper`. `XDG_CONFIG_HOME` and `XDG_STATE_HOME` move them, and `HOPPER_HOME` puts
everything in one folder for a throwaway run. A setting nobody knows stops the start, because a misspelt one would
otherwise be ignored without a word.
