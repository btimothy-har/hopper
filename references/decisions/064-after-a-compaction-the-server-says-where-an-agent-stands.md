---
status: active
areas: [crates/domain, crates/server, agents/omp]
---

## 64. After a compaction the server says where an agent stands

A summary is written by a model, and forgets. So the server fills a template from its own records, and no model has a
part in it. A Foreman gets the standing rules, held blueprints, its Jobs, the open tickets, the number of unread updates
and the newest notes. An Operator gets its tickets and its blueprint.

It is at most 6000 characters, about 1500 tokens. Each part may fill its share, and what it leaves goes to those after
it. A part names the tool that shows all of it and says how many it left out. A session that goes on from an earlier one
gets the same, as does the first Foreman after another one in the same worksite.

The omp adapter sends it from `session_compact`, straight after the summary. Handling `session_before_compact` would let
it into the summary itself, but omp 19.8.11 then stops compacting in the background, and the agent has to wait.

In the middle of a turn omp waits for no extension, and would hand the words over one step late or start a turn for
them. So the adapter adds them to what the model reads instead, at one place, until the next compaction.
