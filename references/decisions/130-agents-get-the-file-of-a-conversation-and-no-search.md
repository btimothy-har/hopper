---
status: active
areas: [crates/engine, crates/server, crates/store]
---

## 130. Agents get the file of a conversation, and no search inside Hopper

The owner asked whether a Foreman and Operators "have a way of looking up transcript file paths for search". They had
none. They get two tools: `find_jobs` finds the Jobs of their worksite by what they worked on, and `get_transcript`
gives the file of one Job or one Foreman. "The transcript tool shluld be 1:1", the owner said.

- **A path, and the agent searches in the file with its own shell.** Weighed: a search inside Hopper over the
  transcripts. It would need an index or a second copy of hundreds of MB, and agents search well with the tools they
  have. The cost is that the agent reads the engine's own form of a conversation, and that a file the engine cleared
  away is gone.
- **The engine says which file it is,** through the contract, so the server guesses nothing about an engine.
- **One file, the newest conversation.** A conversation left with `/clear` within a run is not found, and a table of all
  of them was weighed and is not worth it yet: earlier files that the store still names are mostly gone from the disk.
- **Jobs are found in what Hopper has already,** spelled roughly as notes are: names, tickets and what was said at their
  end, and the goals, steps and results of blueprints. Nothing is written down for the search.

Tried once with a real model: an agent asked what an earlier Job had seen found the Job and answered from its file
without reading it whole.
