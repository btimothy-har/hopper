# Architecture

One server, installed as one binary, `hopper`, that serves a web app and runs agents in terminals of Herdr's core.
`AGENTS.md` says which folder holds what. The reasons are in [the decisions](decisions/README.md),
and what a word means is in [the glossary](glossary.md).

## What Hopper never guesses

Three facts are never guessed. A change that would guess one is wrong.

| Fact | The rule | The closest tests, and what they show |
| --- | --- | --- |
| Who an agent is | Not read from names, terminal addresses, clocks or the environment: the server mints an id, and a session's key says which agent asks | `an_agent_is_who_the_records_say_until_its_job_closes` (`crates/store/tests/store.rs`): the records say who asks. `each_side_has_its_own_routes_and_an_ended_run_has_none` (`crates/hopper/tests/binary/agents.rs`): a session's key opens its own routes. `only_this_servers_terminals_on_this_machine_count` (`crates/host/src/terminals/tests.rs`): a terminal counts by its labels. No test shows that clocks or the environment are not read |
| Whether a message landed | Sent does not mean received. Only the agent's own side can say that a post was taken | `a_post_is_handed_out_until_it_is_taken_and_then_never_again` (`crates/store/tests/sessions.rs`), `an_idle_a_busy_and_a_restarted_agent_get_each_post_once` and `a_server_that_dies_doubles_nothing` (`crates/hopper/tests/binary/agents.rs`) |
| What an agent's state means | It says what the program is doing and nothing else: a turn that ended is not work that is done. When nobody can tell, it does not show the last value | `an_agent_waits_when_it_is_stuck_or_stopped_with_open_work` (`crates/domain/src/fleet.rs`): one at rest with tickets still waits. `an_engine_that_never_calls_is_starting_for_as_long_as_its_program_runs` and `an_agent_starts_in_its_folder_with_a_key_and_shows_what_it_does` (`crates/server/src/crew_tests.rs`): a start that is not over shows as starting, and a lost feed as unknown |

## The binary

- **Inside:** the server, the command line, the web app, the prompts and each engine's adapter. The machine needs no
  Node, pnpm or Rust for Hopper.
- **Outside:** `herdr-core` and the engines, Claude Code and omp. They are updated apart from Hopper. Before each
  session and check Hopper asks the engine its version and refuses one that is too old, saying what to run. The core's
  version is not checked.
- **Files an engine must read** are unpacked into a folder named after what is in it (`crates/host/src/unpack.rs`). An
  upgrade never changes files under a running session, and a session keeps its version until it restarts.
- **Install:** one command puts the binary in place, makes Hopper's folders and starts it at login, through launchd on
  macOS and systemd on Linux (`crates/host/src/service.rs`). On Linux it also turns lingering on, so that the server
  runs with nobody logged in (decision 126).
- **Upgrade:** stop the server, back up, upgrade the database, swap the binary and start the new server. If it does not
  answer, or a step before fails, the old binary and the store as it was are put back. The server that answers then
  takes the running sessions back (`crates/hopper/src/install.rs`, decision 55). The store from before is kept in
  `backups/before-upgrade`, which only an attempt that succeeds replaces (`crates/hopper/src/backup.rs`).
- **What lasts** is in the store, one SQLite database: every post, ticket and note, and each walkthrough whole, with its
  pictures, its diff and its comments (decision 136). The files that come with posts are beside it, and go some time
  after their last use (decision 88). The daily backup copies the store alone.
- **Uninstall:** stops the server and removes the program, its service, the engines' files and the logs. The data, the
  backups, the working copies, the key and the settings stay. It refuses while agents are running, unless told
  `--stop-agents`.

The server listens on 127.0.0.1, on port 7430 unless the settings say another. The branches of Jobs and Foremen start
with `job/`, and those that the Claude Code adapter makes for subagents with `worktree-`. One server at a time has a
state folder, by a lock (`crates/server/src/folders.rs`).

## The Herdr boundary

Herdr is a module in `crates/host`, `terminals`. It starts, ends, lists and watches sessions, presses keys, reads the
screen and attaches a person. Nothing else names Herdr, and agents and adapters never know it is there. It speaks to
`herdr-core` alone, and nothing may need the Herdr app. Only `Window` there speaks to the app, and only for a person who
is in it: the app shows no terminal that was started this way, so `hopper open` attaches to it, in a tab of the app when
it runs in one (decision 62).

| Herdr's core, for every engine | The adapter in the session |
| --- | --- |
| Start a session and keep it alive | Say which conversation this is |
| Report state: working, blocked, done, idle, error, gone | Confirm that a post was picked up |
| End a session with all that can be traced to it (decision 117) | Say that a turn ended and which posts it read |
| Show the terminal's screen, and press keys | Offer the tools |
| | Put before the agent where it stands after compaction |

Sessions outlive the server. When it restarts, it lists the core's terminals and takes back those with its labels. A
reboot ends them. The server then starts the core if nobody else has, and resumes the conversation of each agent that
was running in a new session. One that was still being started has ended, and needs Restart. It never stops or restarts
a core, because a person's own terminals live in it.

What a running agent is doing comes from Herdr, which reads what the engine tells its terminal, or the omp adapter when
omp cannot start a turn. There is no route on the server for an agent to report its state. Starting, ended and closed
come from the server's records (`crates/server/src/crew/shown.rs`).

- **Done means the turn ended, not the work.** The app shows it as Done. The Foreman of an Operator is told when the
  Operator sits idle with a claimed ticket (decision 61).
- **Subagents.** A Claude Code agent counts as working until what it left running has ended (decision 77).
- **State never proves that a post landed.** Only the agent's side does: `taken`, or reading the post with a tool.
- **Unknown is a state.** When Herdr's feed drops, a running agent shows as unknown, or as failed with the reason once
  the core cannot be started.
- **A setting can switch it off:** omp's `terminal.programStatus`, which `agents/omp/recipe/session.yml` sets to true.

The terminal stays, although engines can run without one. Something has to hold a session while the server restarts,
one mechanism then covers every engine, and a person can still look inside.

## The engine contract

Hopper supports Claude Code and omp alike. A scripted fake engine is for the tests (`crates/engine/fake`).
[The engines' text](engines.md) has what a running session says to the server.

The recipe implements `Engine` (`crates/engine/src/contract.rs`) and is linked into the binary. It is a small crate in
the engine's own folder, and outside that folder only the crate's name says which engine it is.

| Call | What it is for |
| --- | --- |
| `can` | What the engine offers: delivery while busy, telling subagents apart, its words for efforts, and whether subagents can have a model or an effort of their own |
| `installed` | The version on this machine, or why it cannot be used |
| `models` | The models the person can use, for the settings page |
| `files` | The files its sessions read |
| `command` | The program, settings and files that start or resume a session. Herdr runs it |
| `subagents_branch` | Which worktrees in an agent's folder are its subagents', and the branch made for each. The server saves what is in them when the agent closes |
| `transcript` | Entries in Hopper's own format, for the session view |
| `run_once` | A prompt and a JSON schema, for a check or either summary of a channel. Answers with a result that fits, or an error |

The adapter runs inside the session and asks the server. The server never calls it, so a session opens no port. It
sends `session` at the start and whenever the conversation changes, and gets the role's tools and prompt text.
It asks `next` for posts, says `taken` for each that entered a turn, `turn-ended` with what the agent read, `compacted`
when the conversation was shortened, and `tool` for a tool call.

- There is no call for state, which Herdr knows, and none for stopping: Stop ends the program (decision 117).
- The session reference is opaque. The server stores it and never reads it.
- The contract's tests ask of an engine only what its `can` offers. An engine that lacks something needs a fallback in
  the server first. None is built, since both engines offer all that is needed.
- Tool names, schemas and texts live once, in `crates/engine/src/tools`, and what they do in the server
  (`crates/server/src/agents/tools.rs`). An adapter registers that list the native way of its engine.
- The server enforces what goes through its tools. Nothing checks where an agent changes files or what it runs
  in its shell: its first message tells an Operator to stay in its copy, and a subagent that is given no copy of its own
  works in its agent's folder (decision 125).
- What the server has to know is sent to it. An adapter also keeps state of its own, such as the Claude Code adapter's
  copies for subagents, which is lost with the session. What must outlive it is on the disk: the next start finds copies
  that were left (decision 77).
- `end_step` answers only when the check of its step is over, which can take an hour. The adapter gives up on a request
  after four minutes and asks again with the same call. A result that no call waits for arrives as a post
  (decision 118).

## Where an agent can stop for a person

Nobody may be at an agent's terminal, so Hopper is set up so that as little as possible waits there. Most of this is set
in each engine's recipe (`agents/omp/recipe/src/lib.rs` with `session.yml`, and `agents/claude-code/recipe/src/lib.rs`).
The tests in `agents/omp/recipe/tests` repeat most of those of omp's stops that a command, a setting, a sign-in or a
missing model can cause. Those in `agents/claude-code/recipe/tests` cover some of Claude Code's: approval, the tools it
has, the person's plugins and a person who is signed out.

| Stop | omp | Claude Code |
| --- | --- | --- |
| Tool approval | `tools.approvalMode` is `yolo` and no folder is restricted. The adapter allows, once, what the person's own settings still ask about. What they forbid stays forbidden | `--permission-mode dontAsk` with a list of allowed tools. What the person's settings deny stays denied, and what they want to be asked about is refused |
| A question to the person | `ask` is off. The agent asks in a post (decision 86) | No tool that asks is on the list |
| Plan approval | Plan mode is off. A Blueprint needs no approval, and the Foreman answers one that is held (decision 84) | No plan mode on the list |
| A command that wants a password or a yes | The agent starts with no controlling terminal (`crates/host/src/hold.rs`), so nothing can ask there. git and SSH are told never to prompt, and `PI_NO_PTY=1` removes the interactive option | The same launcher, and the same for git and SSH |
| A form from an MCP server | MCP servers are off (decision 115) | The same, by `--strict-mcp-config` |
| A dialog from the person's own extensions | Of extensions, only Hopper's own are loaded | The person's plugins are off, but for built-in ones and those that the repository turns on (decision 80) |
| The agent changes a setting of the engine | Cannot be turned off. `ask.timeout` refuses it after a second | |
| Consent to report a tool problem | `dev.autoqa` is off | |
| Sign-in expired, or a usage limit | The turn ends as `error`, with the reason, and its agent counts under Agents. Signing in again happens on the machine | Asked before each session, so somebody who is signed out is told that |
| No model chosen, or no sign-in for it | omp would sit at `idle` with the post unsent. The adapter reports an error with the reason, and the post goes in once turns work | |
| First start | The setup wizard and the worktree question are off. An offer to import other tools' settings can appear once. It shows as `blocked`, and Escape clears it | Claude Code asks once whether you trust a repository, and again when its folder is another one (decision 132). Its agents wait at their terminals until the person answers |
| After Escape cut a turn off at its terminal | | Takes no post until somebody has typed at its terminal (decision 77) |
| Resuming when the folder is gone | By the session file's path, never by its id | By the file's path |
| Updates | The check at start and updates are off | `DISABLE_AUTOUPDATER=1` |
| Login shell start-up | The server reads the shell's environment before a start, then starts the agent with no shell (`crates/host/src/shell.rs`) | The same |
| macOS pop-ups for folder or keychain access | Nothing in Hopper answers one. They could not be caused on purpose | Not tried with Claude Code |

An empty cell means that nothing is written here about that stop for that engine, and not that there is none. In omp's
column, every stop but those of the last three rows was caused on purpose with omp 19.8.11 on macOS.
[omp-settings.md](omp-settings.md) has each setting and what happens without it.

**Safety net:** an agent's page shows its terminal screen as plain text, with buttons for Enter, Escape and the arrow
keys.

## The data model

- **Worksite:** a repository, or a folder in one. It names its store, which is always `local`
  (`crates/store/migrations/0001_start.sql`). Ticket numbers count per worksite.
- **Floor, Job, agent:** ids the server mints. An agent keeps its id across restarts. A session is one run of it.
- **Ticket:** state, queue rank, holder and assignment. `crates/domain` decides every change.
- **Conversation:** a channel, a ticket's own, or the direct line to one agent. Everything said through Hopper is a post
  in one of these, and a ticket's changes are entries in the same timeline.
- **Change:** what the live feed sends. It names what to read again and carries nobody's words.
- **File:** what the person sends with a post. Its bytes are beside the store. They go 30 days after their last use,
  and not while a ticket that is not closed has the file (decision 88).
- **Summary:** what the older posts of a channel come to, for its Foremen. The posts stay (decision 91).
- **Channel summary:** what the person sees when they come back to a channel: a paragraph or two on where it stands now.
  Each is written from the newest posts by a run of its own and takes the place of the last one (decision 127). A banner
  on top of the channel's page shows it.
- **Routine:** the person's words, days, a time and its zone, and a channel. At that time Hopper gives a worksite's
  Foreman the words as a message of its own (decision 128).
- **Scratchpad:** private to the Foreman. The person can read it from that agent's page.
- **Checker:** has no credential at all. It answers the server, which posts the verdict, and no agent's credential ever
  can.

### One way to talk

- **Who hears of a post:** the agent holding the ticket, anyone mentioned, whoever finished it until it is closed, and
  the worksite's Foreman, for its tickets and for what the person writes in its channels, mostly as a line with a count
  (decision 59). Unread counts are the person's alone.
- **Receipts:** the store keeps posted, taken and answered. The app shows ticks on the person's own posts: one when it
  is sent, two when every agent it is for has seen it (decision 85).
- **Answers are posted by the agent:** what it says in its own chat goes nowhere. One that was written to in a ticket
  and finishes its turn without a word there is told so (decision 102).
- **Stop is a button, not a message.** It ends the agent's program, which stays so until the person restarts it. A post
  to it waits (decision 117).
- **A question is a post:** a Foreman asks the person in a channel, and an Operator asks its Foreman in the ticket
  (decision 86). Held Blueprints are the Foreman's too, and so are Operators whose
  program ended by itself (decision 84).

## The web app

| View | Shows | Can do |
| --- | --- | --- |
| Channels | Worksites with their channels, how each one's Foreman is, and unread counts | Read, write, attach files, add a worksite, open and archive a channel, read a ticket or the worksite's agents beside it |
| Ticket | Text, state, holder, links, its walkthroughs, its texts in the outbox and what the agents said, beside the board or the channel it was opened from | Edit, assign, change state, comment |
| Board | Tickets by state, filtered by worksite and label, with a dot for what agents said and the person has not read. One with others under it has a board of those | File, drag to another state or place in the queue, read the worksite's agents beside it |
| Walkthroughs | By worksite, the five newest and the rest on request, each with its time and how many comments the person has not read. A ticket lists its own in the same way | Find one by its words |
| Walkthrough | What an agent shows of its work, one stop at a time. The bar at the top also leads to the whole diff, where the files that no stop shows come first, and to all comments. A newer one of the same ticket is named. It is opened from its ticket, from `W12` in any text, or from its section (decision 137). Comments stand at their places | Go from stop to stop, change between versions, go to what a letter stands at, comment on any place, send all comments at once |
| Outbox | What agents want to send in the person's name (decision 140): beside the board or a channel, or one text on a page of its own. It has no section. A button at the top right counts what waits in every worksite. A text is opened from there, from its ticket, or from `O12` in any text. It shows where it goes, its context, the text with its remarks under their lines of code, what changed since the version before, and folded its evidence and its command | Approve and stop, say no, edit, comment on any part and send it back, say whether it was sent where nobody knows |
| Agents | State, tickets and a Job's level | Open its session |
| Session | The agent's tickets, branch and working copy, its conversation as it happens with tool calls folded, its terminal screen as plain text, a Foreman's notes, and for a Job the check that runs and what earlier ones did | Stop, restart, close, and press Enter, Escape or arrow keys at its terminal |
| Settings | What `settings.json` says and which engines are ready, in tabs | Change it, but for the port (decision 78) |

- On a phone, the same pages in one column with five tabs at the bottom: Board, Channels, Walkthroughs, Agents and Settings.
- A proxy such as `tailscale serve` can bring the app to a private network, under a name that the list of allowed host
  names has (`crates/server/src/hosts.rs`). The person allows a name on the settings page or with `hopper link ADDRESS`,
  and it counts at once.
- The session view shows whatever the agent saw, secrets included, so only the person's sign-in opens it.
- What the app leaves out on purpose is in decision 85.
