---
status: active
areas: [crates/domain, crates/server, agents]
---

## 81. A check keeps which model it used, and how much

- **It is on the step, in the blueprint itself,** beside what the Checker found. The rule that ends a check writes both,
  so neither is ever there without the other, and no table is needed.
- **A check that failed or took too long has it too,** as far as the engine still says. That is when somebody wants to
  know. An engine that says nothing leaves the list empty.
- **It counts tokens, not money.** What they cost depends on the person's plan and changes with time.
- **Claude Code says it with its answer. omp says it only in its record of the conversation,** so a check's omp writes
  one into a folder of its own, which is removed when the check is over.
- **Agents do not get it.** `read_blueprint` leaves it out, since it would take room in every answer and help with
  nothing.
- **It keeps when each run began and ended, and its limit.** A check that a restarted server runs again has a run for
  each time. The one that was cut off has no end, since nobody knows when it stopped. A check from before this has no
  times, and none are made up.
- **A hold after a check without a result says both,** how long it ran and what the limit was, in its `why`.
- **Agents get the times,** as words beside the blueprint in `read_blueprint` and in `list_jobs`.
- **What was done in a check is kept beside this,** in a file for each run (decision 108).
