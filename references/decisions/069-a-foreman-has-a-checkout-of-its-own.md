---
status: active
areas: [crates/host/src/git, crates/server]
---

## 69. A Foreman has a checkout of its own

The person's folder has whatever branch and unfinished work they left there, and nobody may change it. So a Foreman
works in a worktree of the default branch, or in the folder in it that matches its worksite.

- The remote is `origin`, or else the only one there is, whatever its name, also when that one is there for something
  else, such as a deployment. Several without an `origin` count as none, since nobody can say which it is. An only
  remote with another name was ignored before, and work started from the local default branch, which may be older
  without a word.
- Without a remote it starts from local `main` or `master`, or else from the branch that the person has checked out.
- It starts where a Job's copy does: from the remote's default branch, fetched then.
- When the remote stays away, both start from the default branch as it was fetched last, only where git has a record of
  which one that is (`refs/remotes/origin/HEAD`), or from the local default branch, only where the repository has no ref
  of the remote at all. Everything else is refused with git's reason, a Job and a Foreman alike, except a Foreman
  before the first commit, as said below. Refused is also a repository that was pushed from and has no such record yet,
  whatever the remote's name: a push leaves a ref and no record, and nothing is guessed from it. Refusing a Job always,
  as was done at first, since its work would be behind from the start, stopped work whenever the remote was away for
  seconds.
- Whoever starts that way is told once, in its own line, that it may be behind, why, and how it catches up.
- A start that reaches the remote writes that record where there is none, so that a repository made here has it like a
  clone. Like a clone, it then stays with that branch when the remote makes another one its default and keeps the old
  one: new starts, the refresh of a Foreman's checkout, the look whether work has landed and the clean-up of branches
  all go by the old one, until somebody runs `git fetch origin && git remote set-head origin -a`. Without the fetch git
  refuses, since Hopper fetches the old branch only. Hopper never changes a record that is there: pull requests and
  open Jobs still aim at the old branch.
- A start that reached the remote notices such a change.
- The Foreman is told of it, also when a Job's start found it, and tells the person. The Operator is not. One gap is
  accepted: when the default goes back and then moves to the same branch again, and nobody changed the record, the
  second time is not told.
- In a clone that holds one branch, as `--single-branch` and `--depth 1` make it, the command that the Foreman passes on
  fails, since the fetch does not bring the new branch, and the record stays. There `git remote set-branches origin '*'`
  comes first. From then on such a clone fetches every branch, so the message does not advise it.
- The worksite's set-up command runs in it when it is made, with the same limit as in a Job's copy. Without what it
  installs, a Foreman of a worksite that needs packages could run nothing there.
- The Foreman's start waits for it, since a folder that is half installed is worse than a start that takes longer.
- Files that the command leaves and git does not ignore keep the checkout from being brought up to date (decision 70).
  Hopper does not remove them: what a person's own command made is not thrown away without their asking.
- Outside git it works in the worksite itself. So it does before the first commit, when there is nothing to check out,
  where there is no remote, or the remote is empty or gives no answer. A Job is refused, and told which command makes a
  commit, or git's reason where the remote gives no answer. Giving each Job a branch without a commit would not do: git
  refuses to merge the second one, whose history has nothing in common with the first.
