---
status: active
areas: [crates/server, web]
amends: [82, 91]
amended_by: [105]
---

## 99. Each level of a Job has a model of its own, and a summary has the Foreman's

The owner wants high, default and low "set specifically". So the page has a row for each, and each takes a model and an
effort of its own. This changes decisions 82 and 91.

- **Taken back by decision 105:** that a level without a model or an effort uses what its engine is set to, and nothing
  from another level.
- **A summary without a model of its own takes the Foreman's,** field by field like the rest. The Foreman's engine
  writes it. The low Job's model, which it took before, may be one for an engine that no Job works on.
