---
status: active
areas: [crates/server, crates/store]
---

## 33. A mark that nobody knows is passed over

An adapter repeats what it reports until it is answered, whatever the refusal says. After a restore the store may not
know a mark it once gave out, and refusing it would keep that session busy for ever. So the report is accepted and does
nothing. The post, if the backup has it, is handed out again under a new mark.
