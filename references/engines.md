# Engines and sessions

How the server works with an engine, and what a running session says to the server. The Rust trait and the shapes are in
`crates/engine`, whose comments say what each field means. The reasons are in
[architecture.md](architecture.md#the-engine-contract).

## Two halves

- **The recipe** implements `Engine` and is linked into the binary. It says how to start or resume a session, reads
  transcripts, and answers one question outside a session.
- **The adapter** runs inside the session. It asks the server and is never called, so a session opens no port.

## More than one

A server can hold several engines, each under a name. `main.rs` lists them, and says which is the default: Claude Code.
`settings.json` says who works on which. The web app's settings page changes it too, and either counts at once:

```json
{
  "engines": {"foreman": "omp", "operator": "claude-code", "checker": "claude-code"},
  "worksite_engines": {"/path/to/a/worksite": {"operator": "omp"}},
  "models": {"omp": {"job_high": {"model": "a/model", "effort": "high"}}},
  "worksite_models": {"/path/to/a/worksite": {"omp": {"checker": {"effort": "low"}}}}
}
```

No role is saved without an engine (decision 134). A worksite gets a copy of `engines` when it is added, and keeps it:
a later change of `engines` is for worksites added after it. A first start after an upgrade from before 0.6 writes omp
where nothing was chosen. An entry that somebody took out is read as what is in `engines`. A model or an
effort that is left out of `worksite_models` comes from `models`. What is left out of both, `job_high` and `job_low` take
from `job_default`, and `summary` from `foreman`, and for the rest the engine decides. An agent
whose conversation has begun stays with its engine, whatever is set later. An engine that is missing or that nobody
knows stops only the agents and checks that need it, and each says why (decision 74).

`Launch` and `Once` carry the model and the effort for the agent and for its subagents, as the person wrote them. Where
one is missing, the engine says nothing about it to its program. `Can` lists the efforts it knows, and says whether
subagents can have a model or an effort of their own (decision 82). `models` lists the models for the settings page.

To add one, implement `Engine` in `agents/<engine>/`, and add `.and(NAME, make)` in `main.rs`.

## What a running agent keeps

An agent keeps the engine files, the tools and the flags of its start until it starts again, also over a restart of the
server. `Engine::carried` says which files a role reads and the fixed words of its start. A start writes a mark of
those and of the role's tools on the command line of the process that holds the session, `--carries=…`, before the
engine's own command. The server reads the command line back and compares the mark with what it would hand out now,
so the store keeps nothing of it. A session that 0.4.1 or earlier started has no mark. It is judged by the folder of
the engine's files, which its command line names too.

Put into `carried` what a change of would reach an agent with its next start alone. What the person set, and what
differs from start to start, stays out.

## What an adapter sends

Every request is a `POST` of JSON with the session's key as `Authorization: Bearer`. The key says which session is
asking. The address and the key are in `HOPPER_SERVER` and `HOPPER_KEY`. An adapter hides the key from the
commands the agent runs, so that `env` does not print it into the conversation. That is tidiness and no protection: the
agent runs as the same user and could find it, so the server lets a key do only what its agent may.

An engine waits for its adapter's start for 30 to 40 seconds and then takes turns without the server's answer. The
agent works on meanwhile, and gets its rules and tools once the server has answered (decision 125).

| Path under `/agent/v1/` | Takes | Answers with |
| --- | --- | --- |
| `session` | `Opened`, at the start and whenever the conversation changes | `Brief`: what the server adds to the system prompt, if anything, its tools, and where the agent stands if it goes on |
| `next` | `Ask`, with the posts it holds that have not entered a turn | `Next`, after at most 25 seconds |
| `taken` | `Taken` | `{}` |
| `turn-ended` | `TurnEnded` | `{}` |
| `compacted` | `{}` | `Reminder`: where the agent stands |
| `tool` | `ToolCall` | `ToolResult` |

- **Every request may come twice.** The adapter repeats it until it is answered. A `taken` repeats its mark, a turn its
  key, and a tool call its id, so the server can tell.
- **`401` ends it.** The session was ended, and the adapter stops asking. Any other refusal of a repeated request is
  tried again.
- **A post is handed out until it is taken,** also to the next session of the same agent. If it did enter the
  conversation before a crash, the adapter finds its mark there and reports it as taken, without another turn.
- **A mark is minted when the post is first handed out,** and kept with it. The post's words are older, so nobody can
  have written the mark into them.
- **A Foreman also gets a line that counts the updates that wait,** as a delivery like any other. It has a mark, and
  `taken` says that the line was seen. It belongs to no conversation, so nothing answers it.
- **Where an agent stands is put before it without starting a turn:** straight after its conversation was shortened, and
  when a session goes on from an earlier one. The server writes it from its records (decision 64). A Foreman gets a line
  for each of its open channels with it (decision 91).
  In the middle of a turn omp would take it one step late, or start a turn for it. So its adapter keeps it out of the
  conversation then, and at one place in what the model reads. It waits for the server for two seconds at most.
- **`turn-ended` names every post that the agent read in the turn,** also in one that a person started by typing. An
  agent that wrote nothing in a ticket where it was written to is told so. Its last words come too, and are posted
  nowhere.
- **A stopped turn is not followed by another.** Whoever pressed Escape has something to say first. Posts that the agent
  had not read by then count for the next turn. Those it had read count for it only if a person starts it by typing.
- **`taken` comes before a tool call that follows it,** so that what the agent writes counts as an answer to what it
  read.
- **A session that cannot start turns says so and stays,** for example with no model. Its state is an error with the
  reason, since the person may be at its terminal and can put it right there. The post it could not take goes in as soon
  as turns work again, or to the next session, because it was never reported as taken.
- **A tool call may take four minutes.** After that it is sent again with the same id, also while the first is still
  being worked on.

## What keeps an agent from waiting unseen

Nobody may be at an agent's terminal. Hopper does three things about that for every engine. What an engine's own
settings do is in [omp-settings.md](omp-settings.md) for omp, and for both side by side in
[architecture.md](architecture.md#where-an-agent-can-stop-for-a-person).

- **The engine has no controlling terminal.** A launcher between Herdr's core and the engine starts it in a session of
  its own (`crates/host/src/hold.rs`, decision 18), and a question outside a session gets the same
  (`crates/host/src/run.rs`). So ssh, sudo and whatever else opens `/dev/tty` fails at once. Without that it waits while
  the engine reports `working`, and nobody would know.
- **A start is proven by the adapter's first call, `session`, and not by a state.** An engine can sit at `idle` before
  its adapter runs, which looks like an agent with nothing to do. Until the call comes the agent shows as starting, for
  as long as its program runs. Only `blocked` and an error show before that, since a question at the first start would
  otherwise look like a slow one (`crates/server/src/crew/shown.rs`).
- **`blocked` carries a reason.** The core says what kind of answer is wanted, a permission, a question or a sign-in,
  and a line of the engine's own. The person sees both with the agent, so a stop that nobody thought of is seen too. The
  Foreman hears of an Operator that is still blocked after 30 seconds.

## Tools

`hopper_engine::tools::of(role)` is the list for a role, and `tools::read` turns a call into a typed `Call` or a
refusal to show the agent. The server does what the `Call` says. The list covers tickets, conversations and Blueprints,
and for a Foreman Jobs and the scratchpad too.

An agent opens the files of a post with the engine's own tool for reading files (decision 88). For an image that tool
has to show it to a model that takes one, and must not have another model describe it to one that does not.

A post that brought comments on a walkthrough says only their numbers. The server puts the comments themselves below it,
each with its place in words, when it hands the post over and when `read_posts` shows it (decision 136).

## Code rules

`crates/engine/rules` has rules for code in Python, Ruby, SQL, TypeScript and Rust, one file each. An agent that breaks
one is told after the edit, and so is a subagent. The edit stands (decision 89).

A file is in the form that omp reads. `scope` says which files a rule is for, and `condition` is a pattern that has to
be in what the edit wrote. A rule without a `question` speaks up at once. One with a `question` needs a judge, a small
model that answers it.

| | omp | Claude Code |
| --- | --- | --- |
| How | Reads the files itself, from the folder in `--plugin-dir` | A prompt hook for each language, in the adapter's `hooks.json`. `code_rules.rs` writes it from the files |
| Finds a broken rule | By its pattern, or by its judge | Haiku reads every edit, also for the rules that have a pattern |
| Judge | What the person's omp has: `ttsr.judge`. **Without one it skips the rules with a question and says nothing** | Always on, on the plan that Claude Code is signed in to |
| Waits for the judge | No | Yes, for 30 seconds at most |
| Tells of the same rule again | No, once in a session | Yes |
| The person's rule of the same name | Counts instead of ours. A plugin's does not | Is not loaded: their plugins are off |

Claude Code puts a hook's whole prompt into the conversation when the hook finds something. The adapter cuts it down to
what was found.

To add a rule, put its file in the folder and its name in `crates/engine/src/rules.rs`. Leave out what clippy or a
linter finds. Try it on real code first: one that is wrong half the time teaches agents to ignore the others.

## The Foreman's prompt

`crates/engine/prompts/foreman.md` is a Foreman's prompt on every engine (decision 94). It names no engine.

| | omp | Claude Code |
| --- | --- | --- |
| How it gets there | `--system-prompt-template`, in the place of omp's own | The adapter's `prompt.compose`, in the place of its own but for one line. `HOPPER_PROMPT` says where the file is |
| What the engine adds to it | `foreman-tail.md` in its recipe: skills, the repository's rules, addresses and commands | Nothing. Those come in the conversation |
| The standing rules | After it | After it |

## Skills and the devil's advocate

`crates/engine/skills` has what agents can look up: writing tests, pull requests, publishing in the person's name,
walkthroughs, texts for the outbox and browser checks, and for a Foreman alone, merging. A skill costs a line of the prompt until an agent reads it.
`crates/engine/subagents` has the brief of the devil's advocate, a subagent that argues against a plan or a diagnosis. It
reads and changes nothing (decision 90).

These texts name no engine. An engine's own words are in its recipe: `driving.md`, how to work a browser, which is put
beside the browser skill, and `devils-advocate-head.md`, which goes before the brief.

| | omp | Claude Code |
| --- | --- | --- |
| Where they are | In the folder in `--plugin-dir`, with the code rules | In the adapter's plugin, so their names start with `hopper:` |
| The ones for a Foreman only | In `omp/foreman`, a second `--plugin-dir` that only a Foreman's session gets | In `claude-code/foreman`, a plugin of its own that only a Foreman's session gets, so their names start with `hopper-foreman:` |
| The person's skill of the same name | Counts instead of ours, as does the repository's. A plugin's is hidden by `skills.ignoredSkills` in `session.yml` | A plugin's is not loaded. One in the person's or the repository's own folder is offered beside ours |
| Working a browser | omp's own browser | Playwright in a script, since there is no browser tool: the repository's, or one in a temporary folder, with a Chromium that is on the machine |
| What the devil's advocate works with | What is set for subagents, or its agent's model and effort | The same |

omp takes the last list of `ignoredSkills` alone, so the person's own list does not count in Hopper.

The scripts that send a text of the outbox lie beside its skill, and the server has them too: an agent names one, and
the whole of it is kept with the text (decision 140).

To add a skill, put it in the folder and in `crates/engine/src/skills.rs`, which says whether every role gets it or only
a Foreman, and its name in `session.yml`. A skill must not contradict what the Foreman's prompt and the other skills say
about publishing, asking and merging.

## Testing an engine

`crates/engine/fake` has an engine that follows a script written into each post, a stand-in for the server that can lose
answers and go down, and the contract tests. An engine's crate runs the same tests on itself:

```rust
hopper_fake_engine::contract_tests!(rig);
```

`crates/host/rig` runs the built server in a private core that nobody is attached to. An engine's crate gets every test
there from one list, as the fake does, so a new one covers them all:

```rust
hopper_rig::server_tests!(rig, AfterStop::TakesPosts);
```

`rig` makes a `Rig` of the binary as it ships, with the engine's name, which the settings then give to every role.
`AfterStop` says what the engine does with a post once Escape stopped its turn. What only one engine does has a test in
its own crate.

`phase_2` starts five agents at once, kills one, then kills and restarts the server, and keeps unsaved work.
`phase_3` posts to an idle, a busy and a restarted agent, stops a long turn, and reads an answer in a ticket.
`upgrade` works on a ticket while its server is upgraded, `comes_back` starts a core again, `own_folders` has a
worksite with its own `copies` setting, and `by_hand` and `in_a_workspace` are a person at a terminal.
`two_engines` is not in the list. It has two of them in one server.

The fake speaks to a real server too, and `crates/hopper/examples/fake-hopper.rs` is the whole binary with it. It
has omp as well, and the settings say which does what. Give the server `Fake::new(program, folder)` as an engine and
post `Script::then_say(steps, "words").words()`.

It plays the Checker of a Blueprint too, and follows the last script it finds in what the server asks. Put it into a
criterion of the step, or for a second look into the text of the answer that says an item is fixed:

| The Checker | The criterion |
| --- | --- |
| finds a bug | `PLAY {"say": "{\"criteria\": [{\"number\": 1, \"result\": \"holds\", \"how\": \"read it\"}], \"goals\": [{\"number\": 1, \"result\": \"holds\", \"how\": \"read it\"}], \"breaks\": [{\"wrong\": \"2 + 2 is not 5\", \"how_to_see\": \"cat sum.txt\", \"reproduced\": true}], \"fixes\": []}"}` |
| finds nothing | The same with an empty `breaks` |
| could not check it | The same with an empty `breaks`, and `unchecked` for `holds` |
| agrees that `B1` is fixed | The same with `\"fixes\": [{\"item\": \"B1\", \"fixed\": true, \"remark\": \"yes\"}]` |
| crashes | `PLAY {"say": "I crashed"}`, or no script at all |
| runs too long | `PLAY {"steps": [{"wait": 3660000}]}`. It answers at once that the hour is over |

`crates/hopper/tests/binary/blueprints.rs` does all of these.
