---
status: active
areas: [crates/hopper, crates/store]
---

## 8. One binary

The server, the command line, the web app, the prompts and the engine adapters ship as one file. Database changes are
numbered migrations that run at start, and a binary refuses a database newer than itself.
