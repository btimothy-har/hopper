---
status: active
areas: [crates/server, crates/engine, agents]
---

## 28. An adapter asks, and is never called

A session fetches its posts with a request that the server keeps open. It needs no port, and a server that restarts is
just an answer that comes late. The server says nothing about how an engine delivers a post, and learns only that it
entered a turn.
