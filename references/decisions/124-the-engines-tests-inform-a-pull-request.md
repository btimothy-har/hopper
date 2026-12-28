---
status: active
areas: [.github/workflows]
---

## 124. The engines' tests inform a pull request and do not block it

The engines' tests with the real programs ran in CI only when a pin moved or somebody started them by hand, so two
faults showed only because such a run happened to meet them. The owner said yes to running them on pull requests that
change the engines' code, without blocking a merge.

- **A workflow of their own,** `.github/workflows/engines.yml`, with a filter on paths. `check` cannot wait for a job of
  another workflow, and a pull request outside the paths shows nothing new.
- **A job for each engine,** so that a red one says which. The folders in `agents` give the names.
- **The paths are what is there for the engines:** `agents`, `crates/engine`, the rig, the script that installs the
  core, the `Makefile` and the workflow. The tests also stand on the server and the host, but with those in the paths
  nearly every pull request would run them.
- **A pin's move still blocks,** in `ci.yml`, and so the pins are not among the paths. A run by hand stays there too.
