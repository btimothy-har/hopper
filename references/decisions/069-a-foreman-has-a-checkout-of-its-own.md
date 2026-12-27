---
status: active
areas: [crates/host/src/git, crates/server]
---

## 69. A Foreman has a checkout of its own

The person's folder has whatever branch and unfinished work they left there, and nobody may change it. So a Foreman
works in a worktree of the default branch, or in the folder in it that matches its worksite.

- It is on no branch, and is named after its Floor. So a restart finds it again without the store keeping its path.
- Closing the Floor removes it like a Job's copy: what was not committed is saved as a patch, and commits that nothing
  else holds get a branch.
- The remote is `origin`, or else the only one there is, whatever its name, also when that one is there for something
  else, such as a deployment. Several without an `origin` count as none, since nobody can say which it is. An only
  remote with another name was ignored before, and work started from the local default branch, which may be older
  without a word. Now all that holds for an `origin` holds for it, the refusals too: a Job while it is empty, and a Job
  and a Foreman while it names a default branch that it does not have, or while it is away and nothing below gives a
  start. Each refusal says what helps.
- Without a remote it starts from local `main` or `master`, or else from the branch that the person has checked out.
  When they check out another, new Jobs start from that one. A Foreman's checkout moves to it only if it has all commits
  of the checkout, and otherwise stays where it is, also at its next start, as decision 70 says of commits that are not
  on the default branch. A Job's branch never counts, so that looking at its work changes nothing. Where several remotes
  count as none, neither does the branch that is checked out. The clean-up of branches never goes by it: it would take
  the real default branch for an old one.
- It starts where a Job's copy does: from the remote's default branch, fetched then. A remote that gives no answer is
  asked three times, after pauses of 2 and 5 seconds, and once more if it answers right after that. No try begins once
  15 seconds have passed.
- When the remote stays away, both start from the default branch as it was fetched last, only where git has a record of
  which one that is (`refs/remotes/origin/HEAD`), or from the local default branch, only where the repository has no ref
  of the remote at all. Everything else is refused with git's reason, a Job and a Foreman alike, except a Foreman
  before the first commit, as said below. Refused is also a repository that was pushed from and has no such record yet,
  whatever the remote's name: a push leaves a ref and no record, and nothing is guessed from it. Refusing a Job always,
  as was done at first, since its work would be behind from the start, stopped work whenever the remote was away for
  seconds.
- Whoever starts that way is told once, in its own line, that it may be behind, why, and how it catches up. A slow
  remote together with a fault here, such as a leftover lock of git's, counts as a remote that is away, and git's reason
  is in what they are told.
- A remote that answers and is empty still refuses a Job: the first branch pushed there may become the default, and that
  would be the Job's own. A Foreman starts, since it can help the person to push.
- A start that reaches the remote writes that record where there is none, so that a repository made here has it like a
  clone. Like a clone, it then stays with that branch when the remote makes another one its default and keeps the old
  one: new starts, the refresh of a Foreman's checkout, the look whether work has landed and the clean-up of branches
  all go by the old one, until somebody runs `git fetch origin && git remote set-head origin -a`. Without the fetch git
  refuses, since Hopper fetches the old branch only. Hopper never changes a record that is there: pull requests and
  open Jobs still aim at the old branch.
- A start that reached the remote notices such a change. After the fetch it asks which branch is the default, for 10
  seconds at most, and goes on without an answer. The refresh and the clean-up do not ask. The answer is compared with
  the branch that the start uses, and not with the record: where the recorded branch is gone from the remote, a start
  goes on from the new default already, and there is nothing to tell.
- The Foreman is told of it, also when a Job's start found it, and tells the person. The Operator is not. A Foreman is
  told once for each change from one branch to another, which the key of the message holds, so a restart does not repeat
  it, and a new Foreman hears it once too. One gap is accepted: when the default goes back and then moves to the same
  branch again, and nobody changed the record, the second time is not told.
- In a clone that holds one branch, as `--single-branch` and `--depth 1` make it, the command that the Foreman passes on
  fails, since the fetch does not bring the new branch, and the record stays. There `git remote set-branches origin '*'`
  comes first. From then on such a clone fetches every branch, so the message does not advise it.
- The worksite's set-up command runs in it when it is made, with the same limit as in a Job's copy. Without what it
  installs, a Foreman of a worksite that needs packages could run nothing there. It is not run again when the checkout
  is brought up to date.
- The command is told whom it runs for: `HOPPER_FOREMAN` is `1` for a Foreman, and `HOPPER_JOB` is the Job's name for
  a Job. Both are always set, and empty where they do not apply, as `HOPPER_BRANCH` is for a Foreman, so that a script
  under `set -u` does not break.
- The Foreman's start waits for it, since a folder that is half installed is worse than a start that takes longer. One
  that fails or runs past its limit does not keep the Foreman from starting: it is told, and the command is not run
  again there. One that ends badly while Hopper is being stopped, however it ends, runs again at the next start: a
  service's stop reaches the command too, and a program that is told to stop may end as if it had failed.
- Files that the command leaves and git does not ignore keep the checkout from being brought up to date (decision 70).
  The Foreman is told so once, when the command has ended. Hopper does not remove them: what a person's own command made
  is not thrown away without their asking.
- Outside git it works in the worksite itself. So it does before the first commit, when there is nothing to check out,
  where there is no remote, or the remote is empty or gives no answer. A Foreman has a checkout from its next start
  after that commit. A Job is refused, and told which command makes a commit, or git's reason where the remote gives no
  answer. Giving each Job a branch without a commit would not do: git refuses to merge the second one, whose history has
  nothing in common with the first.
- omp goes back to the folder that a conversation began in, whatever folder it is started in. A conversation from
  another folder is therefore forked into the agent's own.
