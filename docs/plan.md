# Plan

One launch version of Hopper, installed as one binary. Until then only its data has to stay readable: no shims.
There are no dates. A phase ends when its test passes, and the next one builds on it. [handover.md](handover.md) says
where the work stands.

## What Hopper never guesses

Most failures of a crew of agents come from guessing one of three facts:

- **Who an agent is.** Not read from names, terminal addresses, clocks or the environment: the server mints an id.
- **Whether a message landed.** Sent does not mean received. Only the agent's own side can say that a post was taken.
- **What an agent's state means.** It never stands for anything else, such as finished work or a failed start.

## Phases

| Phase | What works at the end | Test that ends it |
| --- | --- | --- |
| 1. Foundation | One `hopper` binary that serves the web app: sign-in, Board, tickets and channels | File a ticket and post in it from a phone-sized screen. Kill the server in the middle of a write, start it again, and nothing is lost. Restore yesterday's backup |
| 2. Headless agents | The Herdr module, the engine contract, the fake engine and the omp adapter. Start, stop and close from the Agents view, and the terminal screen with its keys | On Linux with only Herdr's core and nothing attached: start five agents at once in one repository, kill one, restart the server and take the rest back, and close one with unsaved work. Then cause, on purpose, every stop under "Where an agent can stop for a person" that Linux can have |
| 3. Conversations and sessions | Ticket conversations, channels and direct lines reach agents, with receipts, and agents answer there with a post. A session can be read in the browser | Post to an idle agent, a busy one and a restarted one: each post arrives once. Stop ends a long turn, and the next post still lands. What the agent posts in the ticket answers the question there, and what it says in its own chat stays out of it. The same tests pass on the fake engine and omp |
| 4. Foreman | It opens on a folder, files tickets, sends Operators and asks the person things in a channel | One ticket goes from filed to merged in a throwaway repository, with a person using only the browser |
| 5. Blueprints | Blueprints with checks run by the server | A blueprint with a planted bug is held, and the Foreman answers it. A checker that crashes or runs too long never counts as a pass |
| 6. Acceptance | Everything but the release is ready, tried from local builds. Installing, upgrading and uninstalling from one are part of it | The acceptance checklist below, which ends with the owner trying a local build |
| 7. Release | A workflow that builds the files for macOS on Apple silicon and Linux, the first release, and installing from it | The release checklist below. It starts with the owner's go-ahead |

The release was to come last. The owner had 0.1.0 released before phase 6 was over, and what is left of both
checklists still holds.

Three rules hold in every phase:

- **Tests run against the built binary, from phase 1.** Packaging is then never a surprise at the end.
- **Acceptance runs use throwaway repositories and a throwaway store.** From phase 2 they include real omp sessions,
  which cost tokens.
- **Data that is there still opens.** Every change of the database format is a new numbered migration.

## The binary

- **Inside:** the server, the command line, the web app, the prompts and the built omp adapter. The machine needs no
  Node, pnpm or Rust.
- **Outside:** `herdr-core` and omp. They update on their own. Hopper checks their versions at start and says what is
  wrong.
- **Files an engine must read** (adapter, prompts, settings) are unpacked into a folder per version of them. An upgrade
  never changes files under a running session, and a session keeps its version until it restarts.
- **Install:** one command puts the binary in place, makes Hopper's own folders and starts it at login, through
  launchd on macOS and systemd on Linux.
- **Upgrade:** back up, swap the binary, upgrade the database, restart, and take the running sessions back. If the
  database upgrade fails, the old binary and the backup are put back.
- **Uninstall:** stops the server and removes everything except the data. It refuses while agents are running, unless
  told otherwise.
- **macOS:** without an Apple developer certificate, a copy downloaded in a browser is blocked at first. Installing from
  the command line avoids that.

The server listens on port 7430, and branches that Hopper makes start with `job/`. One repository belongs to one server
at a time, since git locks live inside it.

## The Herdr boundary

Herdr is a module in `crates/host`, `terminals`. It starts, ends, lists and watches sessions, presses keys, reads the
screen and attaches a person. Nothing else names Herdr, and agents and adapters never know it is there.
It speaks to `herdr-core` alone, and nothing may need the Herdr app. The app shows no terminal that was started this
way, so `hopper open` attaches to it, in a tab of the app when it runs in one (decision 62).

| Herdr's core, for every engine | The adapter in the session |
| --- | --- |
| Start a session and keep it alive | Say which conversation this is |
| Report state: working, blocked, done, idle, error, gone | Confirm that a post was picked up |
| End a session with all that can be traced to it (decision 117) | Hand over the final answer |
| Show the terminal's screen, and press keys | Offer the tools and enforce the guards |
| | Put the rules back after compaction |

Sessions outlive the server. When it restarts, it lists the core's terminals and takes back those with its labels. A
reboot ends them. The server then starts the core if nobody else has, and resumes each conversation in a new session. It
never stops or restarts a core, because a person's own terminals live in it.

State comes from Herdr's feed and nowhere else. There is no route for an agent to report its own state. Five limits:

- **Done means the turn ended, not the work.** An agent that is done and still holds a ticket shows as stopped with open
  work.
- **Subagents can mislead.** From its source, omp keeps saying working while it waits for background subagents, but not
  after that wait is interrupted.
- **State never proves that a post landed.** Only `taken` does.
- **Unknown is a state.** When the feed drops, the web app says so instead of showing the last value.
- **Settings can switch it off:** omp's `terminal.programStatus`, and running inside tmux. Launch settings fix
  the first.

The terminal stays, although engines can run without one. Something has to hold a session while the server restarts,
one mechanism then covers every engine, and a person can still look inside.

## The engine contract

Hopper supports Claude Code and omp alike. A scripted fake engine is for the tests.

| Call or event | Where it runs | What it carries |
| --- | --- | --- |
| `command` | Engine recipe in the server | The program, settings and files that start or resume a session. Herdr runs it |
| `run_once` | Engine recipe in the server | A prompt and a JSON schema, for a check or the summary of a channel. Answers with a result that fits, or an error |
| `transcript` | Engine recipe in the server | Entries in Hopper's own format, for the session view |
| `session` | Adapter to server | The session reference, at the start and whenever the conversation changes. The server answers with the role's tools, guards and prompt text |
| `deliver` | Server to adapter | One post, for an idle or a busy agent |
| `taken` | Adapter to server | Which post entered a turn. The only proof that a post landed |
| `turn_ended` | Adapter to server | Which posts the agent read in the turn, and the final answer |
| `compacted` | Adapter to server | The conversation was shortened, so say where the agent stands |
| `can` | Declared once | Delivery while busy, tool guards, telling subagents apart, its words for efforts, and whether subagents can have a model or an effort of their own |

- There is no call for state or for stopping a turn: Herdr does both.
- The session reference is opaque. The server stores it and never reads it.
- The contract's tests ask of an engine only what its `can` offers. An engine that lacks something needs a fallback in
  the server. None is built, since both engines offer all that is needed.
- Tool names, schemas, texts and handlers live once, in the server. An adapter registers that list the native way of its
  engine. MCP stays a spare door for an engine with no extension system, and nobody builds it before one turns up.
- Whatever must hold is enforced in the server. A guard inside a session only catches mistakes early.
- The adapter keeps no state. A restarted session asks the server for everything.
- A check that takes minutes answers at once and arrives later as a post.

The server knows only the trait. The recipe is a small crate in the engine's own folder that the binary links. Outside
this folder only the crate's name says which engine it is. [engines.md](engines.md) has what a session says to the server.

## Where an agent can stop for a person

Nothing may wait at a terminal, since nobody may be there. All but the last three were caused on purpose with omp
19.8.11 on macOS, and [headless-proof.md](headless-proof.md) has what happened. The tests in `agents/omp/recipe` repeat
those that a command, a setting, a sign-in or a missing model can cause, on macOS and on Linux.

| Stop | What Hopper does |
| --- | --- |
| Tool approval | `tools.approvalMode` is `yolo` for the role, and no folder is restricted. The adapter allows, once, what the person's own settings still ask about. What they forbid stays forbidden |
| A question to the person | The `ask` tool is off, since an open dialog holds back every post. The agent asks in a post, answered in the browser (decision 86) |
| Plan approval | Built-in plan mode is off. The Foreman approves (decision 84) |
| A command that wants a password or a yes | omp starts with no controlling terminal, so nothing can ask there. `PI_NO_PTY=1` removes the interactive option, and git and SSH are told never to prompt. The command fails and the agent says why |
| The agent changes an omp setting | Cannot be turned off. `ask.timeout` refuses it after a second |
| Consent to report a tool problem | `dev.autoqa` is off |
| A form from an MCP server | MCP servers are off. No setting limits the wait |
| A dialog from the person's own extensions | Only the adapter is loaded |
| Sign-in expired, or a usage limit | The turn ends as `error`, with the reason, and its agent counts under Agents. Signing in again happens on the machine |
| No model chosen, or no sign-in for it | omp would sit at `idle` with the post unsent. The adapter reports an error with the reason, and the post goes in once turns work |
| First start | `startup.setupWizard` and the worktree question are off. An offer to import other tools' settings can appear once. It shows as `blocked`, and Escape clears it |
| Resuming when the folder is gone | Resume by the session file's path, never by its id |
| Updates | `startup.checkUpdate` and `update.auto` are off |
| Login shell start-up | Read the shell's environment before each start, then start the agent with no shell |
| macOS pop-ups for folder or keychain access | Only the Mac's screen can answer. Clear them once at set-up |

**Safety net:** an agent's page shows its terminal screen as plain text, with buttons for Enter, Escape and the arrow
keys.

## The data model

- **Worksite:** a repository, or a folder in one. It names its store, always `local` for now. When a remote store
  comes, it is the only source of truth and the local server forwards to it. Ticket numbers count per worksite for that
  reason.
- **Floor, Job, agent:** ids the server mints. An agent keeps its id across restarts. A session is one run of it.
- **Ticket:** state, queue rank, holder and assignment. `crates/domain` decides every change.
- **Conversation:** a channel, a ticket's own, or the direct line to one agent. Everything anybody says is a post in
  one of these, and a ticket's changes are entries in the same timeline.
- **Change:** what the live feed sends. It names what to read again and carries nobody's words.
- **File:** what the person sends with a post. Its bytes are beside the store and go when nobody used them for a while
  (decision 88).
- **Summary:** what the older posts of a channel come to, for its Foremen. The posts stay (decision 91). Another one
  tells the person who comes back to a channel what waits on them and what happened (decision 116).
- **Scratchpad:** private to the Foreman. The person can read it from that agent's page.
- **Checker:** has no credential at all. It answers the server, which posts the verdict, and no agent's credential ever
  can.

### One way to talk

- **Who is woken:** the agent holding the ticket, anyone mentioned, and the worksite's Foreman, which gets a line with a
  count (decision 59). Everyone else sees it as unread.
- **Receipts:** each post shows posted, taken by the session, then answered.
- **Answers are posted by the agent:** what it says in its own chat goes nowhere. One that was written to in a ticket and
  ends its turn without a word there is told so (decision 102).
- **Stop is a button, not a message.** It ends the agent's program, which stays so until the person restarts it. A post
  to it waits (decision 117).
- **A question is a post:** a Foreman asks the person in a channel, and an Operator asks its Foreman in the ticket
  (decision 86). Held blueprints and stopped Operators are the Foreman's too (decision 84).

## The web app

| View | Shows | Can do |
| --- | --- | --- |
| Channels | Worksites with their channels, how each one's Foreman is, and unread counts | Read, write, attach files, add a worksite, open and archive a channel, read a ticket or the worksite's agents beside it |
| Ticket | Text, state, holder, links and what the agents said, beside the board or the channel it was opened from | Edit, assign, change state, comment |
| Board | Tickets by state, filtered by worksite and label. One with others under it has a board of those | File, drag to another state or place in the queue, read the worksite's agents beside it |
| Agents | State, tickets, branch and working copy | Open its session |
| Session | One agent's conversation as it happens, with tool calls folded, its terminal screen as plain text, and a Foreman's notes | Stop, restart, close, press Enter, Escape or arrow keys |
| Settings | What `settings.json` says and which engines are ready | Change it, but for the port and the host names (decision 78) |

- On a phone, the same pages in one column with four tabs at the bottom: Board, Channels, Agents and Settings.
- Hopper has a list of allowed host names, so that it can be reached over a private network such as Tailscale.
- The session view shows whatever the agent saw, secrets included, so only the person's sign-in opens it.

## After launch

A remote store per worksite, hosts other than Herdr, other engines, alerts while the page is closed,
signing an engine in from the browser, cost reports, review records, and compaction checkpoints. A new idea joins this
list and not a phase. A phase changes only when its test cannot pass without the change.

## Acceptance checklist

This ends phase 6. All of it runs on local builds, from `make build` or `make release`.

1. The tests that end phases 1 to 5 pass on macOS and Linux.
2. A full ticket, with a Blueprint and a planted bug, finishes on a machine with no Herdr app and nothing ever
   attached.
3. Five agents work overnight in two repositories while the server is restarted several times. No post is lost or
   doubled, and no work is lost.
4. Each kind of guess under "What Hopper never guesses" has tests, or a line saying why it can't happen now.
5. Every view works on a phone over a private network.
6. An upgrade while an agent works keeps all data, a failed one puts the old version back, and uninstalling leaves only
   the data.
7. `make layout` passes, and the fake engine passes the same contract tests as omp.
8. The README says what Hopper does now and how to try it.
9. The owner has tried a local build in a throwaway repository and says go.

## Release checklist

This ends phase 7. Release 0.1.0 did the first two, and the third is open. No tag is pushed and nothing is published
before the owner has said yes to that release.

1. A GitHub workflow builds the release files for macOS on Apple silicon and for Linux on x86-64 and arm64. It is
   there: "Releases" in [AGENTS.md](../AGENTS.md) says what it does.
2. The owner has the tag pushed, reads the draft and publishes it. The README then says how to install it.
3. On a clean Mac and a clean x86-64 Linux machine, with only the binary, Herdr's core and omp: install from the release,
   run a ticket, upgrade to a test version while an agent works, lose nothing, then uninstall and leave only the data.
