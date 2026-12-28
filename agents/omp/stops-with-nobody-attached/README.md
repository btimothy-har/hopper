# Can an agent run with nobody attached?

This is the dated record of a trial: what can stop omp when nobody is at its terminal, and the setting against each.

Yes. This is what happened when each stop was caused on purpose, and what has to be set so that none of them waits.

**Tried on 25 December 2026,** on macOS on Apple silicon, with omp 19.8.11 under `herdr-core` 0.1.23. Nothing was
attached and the Herdr app was not involved. The core had its own `HC_SESSION`, home and folders, and each case had an
omp home of its own. A stand-in model played the tool calls, so every stop was certain to come up. No real model was
used and nothing was run on Linux.

"First settings" are the ones listed before the trial, and four not on that list: `tools.restrictedFolders: []`,
`worktree.onStart: "off"`, `dev.autoqa: false` and `computer.enabled: false`. "Waited" means still waiting when the case
ended, 10 to 14 seconds later.

## What happened

| Stop | With settings that cause it | With the first settings | What stops it |
| --- | --- | --- | --- |
| Tool approval, in the person's settings or the project's | `blocked` | Ran | `tools.approvalMode: yolo` in the overlay wins over both |
| Approval for one tool (`tools.approval.bash: prompt`) | `blocked` | **Waited** | The overlay names that tool: `tools.approval.bash: allow`. An empty map changes nothing, since maps are merged. The adapter now answers for every tool |
| Restricted folder | `blocked` | Ran, with `[]` | `tools.restrictedFolders: []`. It asks in `yolo` too |
| `ask` tool | `blocked` | Refused, and the turn went on | `ask.enabled: false` |
| Plan approval | `blocked` | Refused, and the turn went on | `plan.enabled: false` |
| Agent changes an omp setting (`cfg://`) | `blocked` | **Waited** | No setting turns it off. `ask.timeout: 1` refuses after a second. Tried through the write tool, for good, and through the shell |
| "Report a tool problem" asks for consent | `blocked` | Ran | `dev.autoqa: false`. It is on by default, and omp's prompt tells the agent to use it |
| Form from an MCP server | `blocked` | **Waited** | Only `mcp.allowedServers` with a name that does not exist, which turns every MCP server off. `ask.timeout` does not apply, and Escape did not close the form |
| Dialog from the person's own extension | `blocked` | **Waited** | `--no-extensions`. The adapter still loads, since it is named with `--extension` |
| Command that reads the terminal itself | `working` | **Waited, as `working`** | A start with no controlling terminal, below |
| Command that reads its input, with `pty` | `working` | Failed at once | `PI_NO_PTY=1` |
| git over HTTP wanting a password | Not tried | Failed at once | `GIT_TERMINAL_PROMPT=0`, and no controlling terminal |
| Setup wizard | `idle` | Ran | `startup.setupWizard: false` |
| Question about a worktree at the start | `blocked` | Ran | `worktree.onStart: "off"` |
| Offer to import another tool's settings | `blocked` before the first turn | **Waited** | No overlay can: omp reads only the person's own file. Escape clears it for good |
| Sign-in expired | `error`, with the reason | The same | Nothing to stop. The turn ends |
| Usage limit for hours | `error`, with the reason | The same | Nothing to stop. omp gives up when the wait is over 5 minutes |
| No model chosen | `idle`, with the prompt unsent | The same | Nothing to set. See below |
| `terminal.programStatus: false` | No state at all | State came back | `terminal.programStatus: true` |
| Resume by id when the folder is gone | Not tried | **Waited, with no state** | Resume by the session file's path. That starts in the new folder and asks nothing |

Two could not be caused here: updates, because this omp came from a package manager and never updates itself, and
macOS pop-ups. Safety checks from a provider belong to the `computer` tool, which stays off.

## Three things this changes

**1. Start the engine with no controlling terminal.** ssh, sudo and anything else that opens `/dev/tty` waited, and the
state said `working`, so nobody would have known. A small launcher between the core and the engine fixes it. It makes a
child, gives it a session of its own with `setsid`, and passes signals and the exit code on. With a prototype of it,
every such command failed at once with "Device not configured". Escape, typed messages and the reported state all
worked, `kill` left nothing behind, and after `kill -9` of the launcher omp was gone within 1.5 seconds.

**2. A start is proven by the adapter and not by a state.** With no model, omp sat at `idle` with its first prompt
unsent, and the setup wizard looked the same. `idle` looks like an agent with nothing to do. The server should treat a
session as started when the adapter's `session` call arrives, and show the terminal's screen when it doesn't.

**3. `blocked` carries a reason.** The core passes on omp's `kind` (`permission` or `question`) and a line that says
what it waits for. Waiting on you can show that line, so a stop nobody thought of is still seen. A `/dev/tty` prompt and
the resume question were the only ones that did not show up this way.

## Also seen

- The adapter's turns are not the only ones that cost tokens. omp also asks the model for a title and guesses the
  person's next message. Both are wasted here, so look for their settings when building the adapter.
- With MCP servers on, omp keeps them in a background process that outlives the session.
- On macOS a socket path may have 103 bytes. The default temporary folder uses half of them, so tests need short names.
- After Escape the state is `idle`. After a turn that finishes it is `done`.
- From start to a finished first turn took about 2 seconds.
