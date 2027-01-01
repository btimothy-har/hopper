---
status: active
areas: [crates/domain, crates/hopper, crates/server, crates/store, web]
---

## 131. A worksite is made inactive, and never deleted

The owner wanted a worksite out of sight, with its Foreman and Jobs off, and said: "i dont think we ever want to have a
hard delete". **Make inactive** is one mark on the worksite. Everything of it stays, and **Make active** takes the mark
away.

- **Weighed:** a delete, which nobody could take back. Hiding it in the browser alone, which would leave routines,
  summaries and posts spending on something nobody sees.

### One place says it, and each way in asks

The store has the mark and refuses, or finds nothing due. The words are one rule in `crates/domain`.

| Way in | What holds |
| --- | --- |
| Open a Foreman or a Job, also by a Foreman's tool or `hopper` | Refused |
| Restart and reopen, by the person or a Foreman | Refused |
| Any other start, such as after a lost terminal or a set-up command that ends late | Refused where the session is written down, also once the worksite is active again, since the agent is stopped |
| A post of the person's | Refused. Nothing of the person's waits there unseen |
| A post that waits for an agent | Not handed out |
| A routine | Not due |
| A summary, for Foremen or for the person | Not due |
| A check of a step | Not begun. It waits, and runs once the worksite is active |
| A server that starts | Resumes no check of it, and stops what still runs |
| Clearing leftovers after 30 days | Leaves its branches and worktrees |
| Adding its folder, or importing a file of it | Says that it is here and inactive, and where to make it active |

An agent's other tools need a running session, and its sessions end.

### Its agents are stopped as the person's Stop does it

So decision 117 holds the rest: no post, no news of the terminals and no start of a server starts a stopped agent, also
once the worksite is active again. The person presses Restart.

- **An agent without a program counts as stopped too,** one that ended or was being started, or a routine would start
  it once the worksite is active. It is marked in the write that marks the worksite. So is one whose program ends by
  itself later.
- **The mark comes first, and the ending after it.** A server that dies in between leaves agents that run in an inactive
  worksite. The next one stops them, as it looks every few seconds for such. So a Stop that failed is tried again.
- **A check that runs goes on to its end,** as under Stop. It was begun and paid for. The dialog says so, as does this:
  a summary that is being written is finished too.

### What the lists leave out

The store leaves an inactive worksite out of every answer about all worksites: worksites, conversations and with them
unread posts, tickets, blueprints and routines. The server does the same for agents. Asked for by name, its
conversations, tickets and agents still answer, which is how the web app knows what an old link leads to.

An export leaves the mark behind, so that a worksite arrives active.
