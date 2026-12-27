---
status: active
areas: [agents/claude-code]
---

## 77. How Claude Code runs as an engine

By the owner's decision it is an isolated adapter, with settings per role. Its session starts with no permission
prompts, no plan mode and no questions, and without the person's MCP servers. What the person's settings deny stays
denied, and what they want to be asked about is refused, since nobody is there to ask. What each role's model is,
decision 82 says.

- **It runs on the person's plan.** The recipe empties `ANTHROPIC_API_KEY`, which would be billed for every request.
  Before each session it asks `claude auth status`, so somebody who is signed out is told that and not a failed turn.
- **After Escape it takes no post until somebody has typed.** Claude Code does that itself, and the adapter does not get
  around it. A post that comes meanwhile stays waiting in the server and goes in with what the person types. The
  person's Stop ends the program instead (decision 117), and once it is restarted it takes posts at once.
- **Something counts as said when it is on disk.** Claude Code writes its conversation a moment late. The adapter waits
  for that before it reports a post as taken or a turn as ended, or a crash could lose what the server counts on.
- **A subagent changes files only in a copy of its own,** a git worktree from its agent's last commit. The adapter
  refuses it otherwise, a Foreman's too, since two that change the same files would undo each other's work.
- **The adapter makes that copy, in the agent's folder.** Every agent of Hopper works in a git worktree. From there
  Claude Code would make the copy in the person's own folder, and then refuse to write in it.
- **What a subagent commits is recorded, and what the adapter commits for it is not** (decision 73). Claude Code lets no
  git hook run for a plugin, and the adapter does not get around that. So the agent is told to have a subagent commit. A
  branch that has only what the adapter saved stays until somebody deletes it.
- **Its terminal title stays on.** Without it Claude Code does not tell Herdr either whether it works or waits.
- **Nothing is put back by itself.** Claude Code tells the agent where the copy is and names its branch, and does not
  say that somebody has to merge it. The adapter adds that line to the subagent's report. It first commits what the
  subagent left, on that branch, and takes the copy away: it lies inside the agent's folder, where it would pass for a
  change and keep a Job from closing. The branch goes like any other (decision 73).
- **Whatever ends a subagent, its work is kept on its branch and somebody is told.** Only the way differs:
  - **Escape cuts the turn off:** the adapter ends the subagent and saves its work at once. Claude Code's own notice of
    that names the folder, which is gone, and would start a turn that nobody asked for. The adapter puts the branch in
    its place and adds the notice to the conversation, so the agent reads it with its next turn. Of a subagent that
    its agent waited for, Claude Code says nothing, and the adapter says it alone. That sentence was not tried on a
    model. It is taken all the same: it is the tried one for a start after Stop but for the half sentence that is true
    here, and saving the work without a word would be worse.
  - **The program is ended, by Stop, Restart, a crash or a reboot:** the copy stays as it is until the agent starts
    again. The adapter then finds it on the disk, saves the work and tells the agent, without a turn. It saves nothing
    while it is being ended: that would be a race with the kill, and a crash gives no warning.
  - **The agent is closed:** no start follows, so the server saves the work before it removes the agent's folder, and
    the note names the branches. The engine says which worktrees are its subagents'. Files that git ignores go with the
    copy, and the note counts them.
  - **A copy that cannot be saved stays,** such as one where a killed git left its lock. The agent, or the note, says
    where. A copy inside it, of a subagent's own subagent, keeps the one around it too. When Escape cuts off the
    saving itself, the adapter asks git which copies are still there, and tells of them. Where the agent's own folder
    is outside git, it finds none that way, and tells only of those whose subagent had not reported.
  - **Four limits after Escape** lose no work and are left to #125, which wants one rule by what git has in place of
    tracking who read what:
    - A subagent's own subagent may have finished before. Its work is on its branch, but only the subagent that Escape
      ended had read of it, so the agent is not told. The same holds for Stop.
    - Where the person has set that an agent waits for its subagents, one that ended on an API error is told of once
      more after a later Escape, as if it had not finished when the turn was stopped.
    - When Escape comes between the start of a subagent beside the turn and the answer of that call, its branch may be
      told of twice. This was not tried.
    - Where an agent waits for its subagents, a copy that could not be saved, and that the agent has read of, is told of
      once more after a later Escape, as if its subagent had not finished. That holds for as long as the copy is there,
      also when the agent has committed and merged its work by hand. What is on the disk is told of whatever was read.
- **Doubt keeps a subagent's branch.** Telling of a branch with nothing left to merge costs a glance, and deleting one
  wrongly costs work. The adapter deletes only the branch that it made with the copy. It must be untouched or in the
  history of another branch that the agent is on, and checked out nowhere. On Close it goes once its work has landed, by
  the rule for the Job's own branch. Two limits follow:
  - A Foreman's folder is on no branch. When it merges a subagent's commit while that subagent still runs, it is told of
    the branch once more, as if the work were not in its folder. Nothing but that loose HEAD holds the commit, and git
    cannot tell such a merge from only looking at the commit.
  - An agent that has an untouched branch of a subagent checked out is told of it, although nothing changed.
- **What Hopper commits for a subagent is a place to keep work, and never lands as it is:** the agent squashes it. So
  the adapter and the server both commit it without the person's git hooks and without signing. A hook could refuse it,
  and a key could wait for an answer that nobody gives.
- **Where git knows nobody, that commit is by** `Hopper <hopper@localhost>`. On a new machine git would refuse it, and
  the copy would stay. The name goes with that one command and into no git configuration. Where git knows the person,
  they are the author.
- **Subagents and commands may go on beside the turn.** They were off until 27 December 2026, since a turn would end
  without a subagent's work. But a late result starts a turn by itself, and a Foreman could not watch a build without
  staying in its turn. With them on, Claude Code runs every subagent that way. What holds for them:
  - **The agent counts as working until the last one has ended.** Herdr's core says so by itself.
  - **A subagent's copy stays until that subagent has reported,** and no longer goes with the agent's turn.
  - **A turn that Escape cuts off ends them all,** and so does the end of the session, which Stop, Restart and Close
    bring about. Escape between turns ends none, since the adapter does not hear of it.
  - **`end_step` is refused while one runs.** The check would undo what it writes in the working copy, and nobody would
    be told. The adapter refuses it, since the server does not know what an engine has running.
  - **A command is ended after an hour,** and the agent is told. A reminder and the update of a Foreman's folder wait
    until it is at rest, and so does the word that an Operator is idle. Behind a command that never ends they would
    wait for good.
  - **A check has none.** It answers once, so a late result would have nowhere to go.
- **A Claude Code that is killed leaves its commands running,** also one that the turn waited for. Stopping an agent,
  closing it or starting it again leaves none that can be traced to it (decision 117).

omp could work the same way. It would take `apply: false` for Operators too, a line of the adapter's after the `task`
tool that names what to merge, and a branch in the agent's own repository, since omp's copies are repositories of their
own. An Operator would then choose what it takes, and two subagents could no longer collide when their changes are put
back. It would also have to remember to, where omp now does it by itself.
