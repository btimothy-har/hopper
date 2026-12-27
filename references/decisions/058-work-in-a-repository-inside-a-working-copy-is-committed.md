---
status: active
areas: [crates/host/src/git]
---

## 58. Work in a repository inside a working copy is committed there

Git records a repository inside another one, such as a submodule, only as the commit it is at. So neither a saved patch
nor a check has its uncommitted files, and removing the copy deletes its commits as well.

- An Operator cannot file a blueprint or end a step while such a repository has uncommitted files. The refusal names it.
- A copy stays when closing it would lose such files, or commits that were not pushed. The Job's page says why.
- What the outer repository ignores is left out of both, as ignored files always were.
