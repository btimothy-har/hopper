---
status: active
areas: [crates/host/src/git, crates/server]
---

## 73. What agents leave in a repository goes 30 days after somebody last used it

Jobs and agents leave branches and worktrees behind, and nobody clears them away. An agent that does could step on work
that is still going on, so the server does it by a plain time limit, whether the work landed or not. It looks every
hour. `leftover_days` in `settings.json` changes the 30 days, and 0 keeps everything.

- **Only what Hopper or one of its agents made.** git's own hooks (`reference-transaction` and `post-checkout`) record
  that, with the Job, the session and the time. They are set in the environment of a session and nowhere else, so
  nothing is written to the person's repository or settings, and what the person does is not recorded. They run beside
  the repository's own hooks, which `core.hooksPath` would have switched off. They only write down, and never stop a git
  command. A branch of the person's that an agent only commits to stays the person's.
- **They need git 2.54.** With an older git only what the server makes itself is recorded, which is each Job's copy and
  branch. The rest stays.
- **Hooks miss some of it,** so git and the files are asked again before anything goes. The newest commit and the
  branch's own log count as use, and so does any changed file in a worktree. A renamed branch is found again in git's
  log. A worktree that was moved, or made again by somebody else, is left alone.
- **Never** a branch that is checked out, the default branch, a locked worktree, one with another worktree inside, one
  whose last session still runs, or anything of an open Job.
- **Nothing is lost at once.** What was not committed in a worktree is saved as a patch. A deleted branch's last commit
  stays under `refs/hopper/deleted/` for another 30 days: `git branch NAME REF` brings it back.
- **A Job that closes takes its branch along when the work has landed.** Proof comes from comparing the content, since
  git does not list a squashed branch as merged: the default branch has its commits, or the same changes commit by
  commit, or all of it as one commit. Work that was edited while it was squashed, or reverted, counts as not landed.
- **Only local branches.** Those on the remote follow the repository's own settings.
