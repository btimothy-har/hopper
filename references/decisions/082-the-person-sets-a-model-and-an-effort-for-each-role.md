---
status: active
areas: [crates/server, crates/engine, agents, web]
amended_by: [99]
---

## 82. The person sets a model and an effort for each role, and a Job has a level

The owner chose the roles: Foreman, Job high, Job default, Job low, Checker and Subagents, each with a model and an
effort, for each engine by itself, with an override per worksite. Hopper has no default of its own.

- **`models` and `worksite_models` in the settings hold them,** by the name of the engine, since each has its own names
  for models and efforts. The server hands the words on and knows none of them.
- **What is blank is looked up field by field:** the worksite, then what holds everywhere, and for a high or low Job
  then the same two for Job default. If all are blank, the engine gets no word about it and uses what the person has
  there.
- **The Foreman gives the level when it opens a Job,** and so can the person. It is written down once and stays. Without
  one it is `default`. It says how hard the work is, and the settings say which model that means.
- **The settings are read each time a session starts.** So a restarted Job keeps its level and may get another model, if
  the person changed what that level means. A conversation that goes on after its setting was cleared may keep the model
  it had, since that is what its engine does.
- **An effort that the engine does not have stops the agent or the check, with the words to choose from.** The engines
  themselves would pass over it or fail without a reason. A model's name is only checked by the engine.
- **The page offers models in a list and has no field to type one,** by the owner's wish. Each engine says which there
  are when the page asks, and no model is called for it. Next to a model stand only the efforts that it takes. A name
  that the file has and the list does not is shown and kept.
- **What the person set for subagents counts before what the agent asks for.** The agent would otherwise choose a dearer
  one without anybody knowing. A fork in Claude Code keeps its agent's model, since it goes on with the same
  conversation, and gets the effort alone.
- **Both engines can give subagents a model and an effort of their own.** An engine says in `Can` when it cannot, and
  the settings page then has no field for it.
