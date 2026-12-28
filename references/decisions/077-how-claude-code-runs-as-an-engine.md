---
status: active
areas: [agents/claude-code]
amended_by: [125]
---

## 77. How Claude Code runs as an engine

By the owner's decision it is an isolated adapter, with settings per role. Its session starts with no permission
prompts, no plan mode and no questions, and without the person's MCP servers. What the person's settings deny stays
denied, and what they want to be asked about is refused, since nobody is there to ask. What each role's model is,
decision 82 says.

- **It runs on the person's plan.** The recipe empties `ANTHROPIC_API_KEY`, which would be billed for every request.
- **After Escape it takes no post until somebody has typed.** Claude Code does that itself, and the adapter does not get
  around it.
- **Something counts as said when it is on disk.** Claude Code writes its conversation a moment late. The adapter waits
  for that before it reports a post as taken or a turn as ended, or a crash could lose what the server counts on.
- **A subagent's copy of its own is a git worktree from its agent's last commit,** which the adapter makes when one is
  asked for. One without a copy works in its agent's folder, and nothing refuses it a file (decision 125).
- **What a subagent commits is recorded, and what the adapter commits for it is not** (decision 73). Claude Code lets no
  git hook run for a plugin, and the adapter does not get around that. So the agent is told to have a subagent commit. A
  branch that has only what the adapter saved stays until somebody deletes it.
- **Nothing is put back by itself.** Claude Code tells the agent where the copy is and names its branch, and does not
  say that somebody has to merge it. The adapter adds that line to the subagent's report. It first commits what the
  subagent left, on that branch, and takes the copy away: it lies inside the agent's folder, where it would pass for a
  change and keep a Job from closing. The branch goes like any other (decision 73).
- **Whatever ends a subagent, its work is kept on its branch and somebody is told.** Only the way differs:
  - **Escape cuts the turn off:** the adapter ends the subagent and saves its work at once. Of a subagent that its agent
    waited for, Claude Code says nothing, and the adapter says it alone. That sentence was not tried on a model. It is
    taken all the same: it is the tried one for a start after Stop but for the half sentence that is true here, and
    saving the work without a word would be worse.
  - **The program is ended, by Stop, Restart, a crash or a reboot:** the copy stays as it is until the agent starts
    again. The adapter then finds it on the disk, saves the work and tells the agent, without a turn. It saves nothing
    while it is being ended: that would be a race with the kill, and a crash gives no warning.
  - **The agent is closed:** no start follows, so the server saves the work before it removes the agent's folder, and
    the note names the branches.
  - **A copy that cannot be saved stays,** such as one where a killed git left its lock.
  - **Four limits after Escape** lose no work:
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
  wrongly costs work. Two limits follow:
  - A Foreman's folder is on no branch. When it merges a subagent's commit while that subagent still runs, it is told of
    the branch once more, as if the work were not in its folder. Nothing but that loose HEAD holds the commit, and git
    cannot tell such a merge from only looking at the commit.
  - An agent that has an untouched branch of a subagent checked out is told of it, although nothing changed.
- **What Hopper commits for a subagent is a place to keep work, and never lands as it is:** the agent squashes it. So
  the adapter and the server both commit it without the person's git hooks and without signing. A hook could refuse it,
  and a key could wait for an answer that nobody gives.
- **Subagents and commands may go on beside the turn.** They were off until 27 December 2026, since a turn would end
  without a subagent's work. But a late result starts a turn by itself, and a Foreman could not watch a build without
  staying in its turn. With them on, Claude Code runs every subagent that way. What holds for them:
  - **The agent counts as working until the last one has ended.** Herdr's core says so by itself.
  - **A turn that Escape cuts off ends them all,** and so does the end of the session, which Stop, Restart and Close
    bring about. Escape between turns ends none, since the adapter does not hear of it.
  - **`end_step` is refused while one runs.** The check would undo what it writes in the working copy, and nobody would
    be told. The adapter refuses it, since the server does not know what an engine has running.
- **A Claude Code that is killed leaves its commands running,** also one that the turn waited for. Stopping an agent,
  closing it or starting it again leaves none that can be traced to it (decision 117).

omp could work the same way. It would take `apply: false` for Operators too, a line of the adapter's after the `task`
tool that names what to merge, and a branch in the agent's own repository, since omp's copies are repositories of their
own. An Operator would then choose what it takes, and two subagents could no longer collide when their changes are put
back. It would also have to remember to, where omp now does it by itself.
