# omp's settings under Hopper

What Hopper sets so that omp waits for nobody, what each setting prevents, and what happens without it. What
Hopper does for every engine is in [engines.md](engines.md#what-keeps-an-agent-from-waiting-unseen). How the same stops
are handled in Claude Code is in [architecture.md](architecture.md#where-an-agent-can-stop-for-a-person).

Seen with omp 19.8.11 on macOS and a stand-in model. "Not tried" means that nobody has seen it.

The settings are in `agents/omp/recipe`: `session.yml` for every agent, `foreman.yml` on top for a Foreman, `once.yml`
on top when omp answers one question, such as a check. They come through `--config`, which wins over the person's
settings and the project's. Flags and variables are in `src/lib.rs` there.

## What would wait for a person

`blocked` and the other words in code are the state that omp shows.

| Set | Prevents | Without it |
| --- | --- | --- |
| `tools.approvalMode: yolo` | Asking before a tool runs | Waits as `blocked`, when the person's or the project's settings ask |
| `tools.restrictedFolders: []` | Asking about a folder | Waits as `blocked`, in `yolo` too |
| `ask.enabled: false` | The tool that asks the person | Waits as `blocked`. With it the tool is refused and the turn goes on |
| `ask.timeout: 1` | A long wait when an agent changes a setting of omp's (`cfg://`) | Waits as `blocked`. With it the change is refused after a second. No setting turns the question off |
| `plan.enabled: false`, `plan.defaultOnStartup: false` | Approval of a plan | Waits as `blocked`. With `enabled` off it is refused and the turn goes on. `defaultOnStartup` was not tried by itself |
| `startup.setupWizard: false` | The wizard at the first start | Sits at `idle`, like an agent with nothing to do |
| `worktree.onStart: "off"` | A question about a worktree at the start. Hopper makes the working copy | Waits as `blocked` |
| `dev.autoqa: false` | Asking for consent to report a tool problem | Waits as `blocked`. It is on by default, and omp's own prompt tells the agent to use it |
| `mcp.allowedServers: ["none"]` | A form from an MCP server. No server has that name, so all are off (decision 115) | Waits as `blocked`. `ask.timeout` does not apply, and Escape does not close the form. omp also keeps the servers in a background process that outlives the session |
| `--no-extensions` | A dialog of the person's own extensions (decision 115) | Waits as `blocked`. The adapter loads all the same, since `--extension` names it |
| `computer.enabled: false` | The `computer` tool, with the safety checks that a provider asks about | Not tried |
| `PI_NO_PTY=1` | The shell tool's interactive option | A command that reads its input waits, and shows as `working` |
| `GIT_TERMINAL_PROMPT=0`, `GIT_SSH_COMMAND` with `BatchMode=yes`, `SSH_ASKPASS_REQUIRE=never` | git or SSH asking for a password | Not tried without. With `GIT_TERMINAL_PROMPT=0` and no controlling terminal, git over HTTP failed at once. The two for SSH were not tried |
| `--resume` or `--fork` with the path of the conversation's file | A question when the folder of the conversation is gone | By its id, omp waits and shows no state. By the file it starts in the new folder and asks nothing |
| `terminal.programStatus: true` | A person's setting that turns the state off | Hopper is told no state at all |

## What no setting prevents

| Stop | What Hopper does |
| --- | --- |
| The person's own settings ask about one tool (`tools.approval`) | `yolo` does not cover it. The adapter allows each call once, so no tool has to be listed. What the person forbids stays refused (decision 30) |
| An offer to import another tool's settings, before the first turn | Nothing. omp reads only the person's own file for it. It shows as `blocked`, and Escape on the agent's page clears it for good |
| The sign-in has expired | Shows the agent as failed with omp's reason. The turn has ended, and the next post starts another |
| A usage limit | The same. omp gives up by itself when the wait would be over 5 minutes |
| No model chosen, or no sign-in for it | omp sits at `idle` with the post unsent. The adapter turns that into an error with the reason, and the post goes in once turns work |
| A command that opens `/dev/tty` | It fails at once: [no controlling terminal](engines.md#what-keeps-an-agent-from-waiting-unseen) |
| A pop-up of macOS | Nothing. Not tried, since none could be caused |

After Escape omp's state is `idle`, and after a turn that finishes it is `done`.

## What Hopper's subagent works with

Not a stop, but set for the same reason: omp would otherwise do something that nobody chose. Seen in the code of omp
19.9.0.

| Set | Prevents | Without it |
| --- | --- | --- |
| `:<effort>` on the devil's advocate's model, by `adapter/subagents.ts`, when the person set no effort for subagents | A subagent that thinks harder than its agent | From omp 19.9.0, a subagent for which no effort is named starts at the person's `defaultThinkingLevel`, or the model's default, and `task.capEffortAtParent` no longer holds it back. The same goes for other subagents that name none, which Hopper leaves to omp. An effort in `task.agentModelOverrides` stays |

A question without a folder has no tools, so it does not get the file: omp refuses `--extension` with `--no-tools`.
