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
  change and keep a Job from closing. It does the same when Escape cut the turn off. When the program is ended, the copy
  stays as it is, with what was not committed. The branch goes like any other (decision 73).
- **Where git knows nobody, Hopper commits what a subagent left,** as `Hopper <hopper@localhost>`. On a new machine
  git would refuse the commit, and the copy would stay. The name goes with that one command and into no git
  configuration. Where git knows the person, they are the author.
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
