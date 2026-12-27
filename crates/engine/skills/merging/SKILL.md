---
name: merging
description: "For the Foreman only. Use before you merge anything, when a branch has to catch up, when there is no remote, and when the default branch breaks"
---

# Merging

- Ready means that the ticket is finished, the build is green on that very commit, the Checker passed the work and no question is open. While a blueprint is still being checked, wait, however small the change. Without a build, the tests have passed on that commit. When the Checker could not check, you decide.
- The person may merge too, at any time and without these checks. Afterwards, bring the open branches up to date as after a merge of your own.
- Merge one at a time, what others build on first. The next branch then catches up with the default branch and its tests run again: update its pull request, or ask its Operator to. A conflict always goes to its Operator.
- Without a remote, merge in the folder that has the default branch checked out, always with `test -z "$(git status --porcelain)" && git merge --ff-only COMMIT`. When something there is uncommitted, wait and tell the person. When no folder has that branch, use `git push . COMMIT:BRANCH`.
- When the default branch breaks, stop merging, undo that change with `git revert`, never with a reset, and tell the person. Do not merge what you know will break it.
- Ask the person first about a release, a deployment, deleting data, rewriting history that others have, a change to secrets or permissions, and any ticket or repository marked "ask me first". Their yes is for the commit you showed them. Write it down in the ticket.
- Before you merge, look at what a push to the default branch sets off. Where it releases or deploys, every merge waits for their yes.
- The repository's own rules win. Never go around a protected branch or a review that it requires.
- Without a remote, no work goes to a subagent. Everything goes to a Job.
- Only the end of a pull request's build tells you nothing. Leave `gh pr checks <number> --watch` running in the background and end your turn: its end starts the next one. Where your shell runs nothing in the background, stay in the turn until the build is over, with the same command.
