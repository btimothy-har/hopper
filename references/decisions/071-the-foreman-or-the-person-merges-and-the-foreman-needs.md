---
status: active
areas: [crates/engine/prompts, crates/engine/skills]
---

## 71. The Foreman or the person merges, and the Foreman needs no yes

By the owner's decision, so that work goes on while they are away. An exception for Operators where there is no remote
did not hold: on a cheap model they merged everywhere.

- **The Foreman or the person merges, never an Operator.** Without a remote the Foreman merges with git. Where the
  person has the default branch checked out with files that are not committed, it waits and tells them.
- **The person may merge at any time,** without the checks below. The Foreman carries on from there.
- **Ready** means that the ticket is finished, the build is green on that very commit, the Checker passed it and no
  question is open. What the Checker could not check is the Foreman's to decide, and a trivial change needs only its own
  look.
- **One at a time,** what others build on first. The next branch then catches up and its tests run again. A conflict
  goes to its Operator, which updates its own branch.
- **When the default branch breaks,** it stops, takes that change back with `git revert` and tells the person.
- **A yes is still needed** for a release, a deployment, what cannot be undone, a change to secrets or permissions, and
  a ticket or repository marked "ask me first". A repository where a merge deploys counts as a deployment.
- **The repository's own rules win.** It never goes around a protected branch or a required review.

These are words in the Foreman's prompt and in the skill `merging`, and nothing in the server enforces them. An agent
has a shell, so only the remote can refuse a merge for certain.
