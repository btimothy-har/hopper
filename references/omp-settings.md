# omp's settings under Hopper

What Hopper sets when it runs omp, what each setting prevents, and what happens without it. What Hopper does for every
engine is in [engines.md](engines.md#what-keeps-an-agent-from-waiting-unseen). How the same stops are handled in Claude
Code is in [architecture.md](architecture.md#where-an-agent-can-stop-for-a-person).

**Where this comes from.** What a row of the first table says in its last column was seen in a trial on 25 December 2026,
with omp 19.8.11 under `herdr-core` 0.1.23, on macOS on Apple silicon, with a stand-in model that played the tool calls.
Each stop was caused on purpose with nobody attached, and "waits" means still waiting after 10 to 14 seconds. Where a
row says "not tried", nobody has seen it. Nothing was tried on Linux or on a real model.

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
| `GIT_TERMINAL_PROMPT=0`, `GIT_SSH_COMMAND` with `BatchMode=yes`, `SSH_ASKPASS_REQUIRE=never` | git or SSH asking for a password | Not tried without. With `GIT_TERMINAL_PROMPT=0` and no controlling terminal, git over HTTP failed at once. The trial says nothing of the two for SSH |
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
| A pop-up of macOS | Nothing. None could be caused in the trial |

After Escape omp's state is `idle`, and after a turn that finishes it is `done`.

## What is set for other reasons

The reasons are from the recipe and its history. Of these the trial saw only that omp asks for a title and guesses the
next message.

| Set | Why |
| --- | --- |
| `composer.predictions: false` | omp guesses the person's next message after every turn, with a request over the whole conversation |
| `--no-title` | A title costs a request, and nobody sees it |
| `todo.reminders: false` | omp starts up to three more turns when one ends with open to-dos, also when they wait for somebody else |
| `startup.checkUpdate: false`, `update.auto: false` | No check and no update by itself. Updates could not be caused in the trial: that omp came from a package manager |
| `startup.changelogMode: hidden`, `marketplace.autoUpdate: "off"`, `ratchet.enabled: false` | Set since the engine was added. The repository does not say what happens without them |
| `bash.enabled: true` | Every agent commits, pushes and runs tests with it, whatever the person's own omp may do |
| `images.describeForTextModels: false`, with `questionRouting: active` | For a model that sees no images, omp would ask any other that it finds, whatever that costs |
| `skills.ignoredSkills` | An agent gets one skill of each name: [engines.md](engines.md#skills-and-the-devils-advocate) |
| `task.isolation` | A subagent may work in a copy of its own. An Operator's changes are put back (`apply: true`), a Foreman's stay there (`apply: false`) |
| `task.crossInstance: false` | Agents talk through Hopper |
| `task.enableEffort: true` | An agent may say how hard a subagent thinks. `subagent-effort.yml` turns it off when the person set that |
| `task.speculativeLaunch: false`, for a Foreman | A subagent starts when the Foreman has finished asking for it, and not on a guess |
| `advisor`, `memory`, `autolearn` and `goal` off, for one question | Nothing of the person's that speaks up by itself joins in |
| `--plugin-dir` | Brings Hopper's code rules, skills and subagent, and for a Foreman its own skills |
| `--system-prompt-template`, for a Foreman | [Its prompt](engines.md#the-foremans-prompt), in the place of omp's own |
| `--allow-home` | omp would move to a temporary folder when the worksite is the person's home |
| `--model`, `--thinking`, `--extension` with `subagents.ts` | The model and effort that the person set. Without them omp goes by the person's own settings |
| `--print`, `--output-schema`, `--session-dir`, `--no-tools`, for one question | An answer that fits the schema, a record of what was done, and no tools where the question has no folder |
