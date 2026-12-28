---
status: active
areas: [.github/workflows]
---

## 124. The engines' tests inform a pull request and do not block it

A fault in an engine showed only when a pin moved or somebody ran the engines' tests with the real programs by hand.

- **They run on a pull request that changes the engines' code, and inform:** a red run does not block the merge.
- **In a workflow of their own,** since `check` cannot wait for a job of another workflow. A pull request that does not
  change the engines' code shows nothing new.
- **The server and the host are left out of the paths,** though the tests stand on them: with those in, nearly every pull
  request would run the tests. The cost is that a change there can break them unseen until a run by hand.
- **A pin's move still blocks.**
