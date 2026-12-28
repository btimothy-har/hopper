# Hopper

Hopper is an autonomous software factory for your own machine. It takes work from a conversation to a merged pull
request, with a crew of coding agents that plan, build and check each change. This file gives the direction, the map
and how the code is kept apart, and `references/` has the detail.

## Direction

Hopper's words come from a factory, and each one says something about what to build:

- **The person owns the factory, and is not on its floor.** They decide what is built, and a tag, a release and anything
  else that cannot be taken back wait for their yes. Hopper is moving away from the terminal as the place where the
  person and the Foreman talk. So build for the web app first. The person reaches it from the device in their hand, so a
  screen has to work on a phone. Channels are where the person organises their thoughts. They open and archive them,
  since the channels follow their mental model and not Hopper's.
- **The hopper is the bin that work goes into, and the name stands for the whole line it feeds.** The person talks, and
  what they want becomes **tickets** in a queue. The line takes work for any repository, not just this one. Its prompts,
  tools and messages name no command of a repository, and a repository's own rules win over Hopper's.
- **A Foreman runs the floor of a worksite,** a repository where work is done. It thinks with the person about what to
  build, orders the tickets and hands them out, and builds nothing itself. It is trusted with more than an Operator, so
  its role is carried by its words and not by a gate. When a Foreman should not do something, say so in its prompt. Do
  not make Hopper refuse the tool.
- **An Operator works one Job at a bench of its own,** a working copy that nobody else touches. Its **blueprint** has
  the steps, and what has to hold after each. Nothing checks where an Operator changes files: what it is told
  at its start keeps it in its copy. A **Checker** is the inspector: fresh eyes on what was built, before the next step
  begins.
- **An agent speaks for itself.** Nothing it says is posted for it. What agents are told says what to do, and does not
  explain how Hopper works inside.
- **The engines are the machines on the line, and are treated alike.** Claude Code and omp, the programs that run the
  agents, sit behind one seam. What you build for one has to work for the other.
- **Hopper is developed with Hopper, on the machine that runs it.** The agents at work now, you perhaps among them,
  depend on the real store, the real terminals and the real service. A test never reaches those.

## Map

One binary, `hopper`, holds a server, the web app, the command line and a recipe for each engine. The server runs each
agent in a terminal of Herdr's core, a separate program that keeps terminals alive while the server restarts.

| Folder | What lives there | Which of Hopper's crates it may depend on |
| --- | --- | --- |
| `crates/domain` | Every rule, as a pure function: the time, the random bits and the facts are passed in | None, and no outside crate either |
| `crates/protocol` | The shapes of requests and responses. Ids and states are the domain's types | `domain` |
| `crates/store` | Every query and table, in SQLite. A table change is a new numbered file in `migrations/` | `domain`, `protocol` |
| `crates/host` | What touches the machine: git, processes, Herdr. The tests' own machine is in `rig/` | `domain` |
| `crates/engine` | What all engines share: the contract, the agents' tools, prompts, skills and code rules. `fake/` is the scripted engine for tests | `domain`, `protocol` |
| `agents/<engine>` | All about one engine. `recipe/` is linked into the binary and starts it, `adapter/` runs inside its session | `domain`, `protocol`, `engine`, `host` |
| `crates/server` | The HTTP API, sign-in, the live feed, running agents and checks. It joins the parts and decides nothing | All of `crates/` above |
| `crates/hopper` | The binary: command line, install, upgrade, and the list of engines | `server` and the recipes |
| `web` | The screens, in TypeScript. `src/views` has the pages, `src/data` talks to the server, `src/wire.ts` has the shapes | None: it speaks HTTP |
| `scripts`, `.github` | Checks, the installer, builds and releases | |

**How a post gets from the person to an agent and back.** Most changes touch a part of this path:

```text
web/src/views/Conversation.tsx → web/src/data/api.ts
  │ POST /api/v1/conversations/{id}/posts
crates/server/src/routes.rs            finds out who asks, hands it on
  │
crates/store  write_post               one transaction: the post, who it is for, the change record
  │     └─ asks crates/domain/src/deliveries.rs who hears of it
  │ the store says "something changed", which wakes two waiting requests:
  ├─► /api/v1/changes      the live feed: the web app reads again what changed
  └─► /agent/v1/next       the adapter in the agent's session (crates/server/src/agents.rs)
        agents/<engine>/adapter puts the post into a turn, then says /agent/v1/taken
        the agent answers with its `post` tool: /agent/v1/tool → write_post, as above
```

The adapter always asks and the server never calls it, so a session opens no port and outlives a restart of the server.

**How a ticket gets from filed to merged.** The person or the Foreman files it and the Foreman gives it to a Job
(`crates/server/src/crew/`: a working copy, a terminal, an Operator). The Operator claims it and may file a blueprint,
whose steps a Checker checks (`crates/server/src/checks.rs`). It finishes the ticket with a pull request, and the
Foreman or the person merges, never the Operator. What a ticket may do next is in `crates/domain/src/tickets`.

**Where a change goes, by example:**

- **A route for the web app:** its shape in `crates/protocol`, the handler in `crates/server/src/routes.rs`, the query
  in `crates/store`, the types in `web/src/wire.ts`, and a line in `references/api.md`.
- **A tool for agents:** its name and words in `crates/engine/src/tools`, what it does in
  `crates/server/src/agents/tools.rs`. Both engines then have it.

## Structure

`make layout` checks these boundaries, in comments and prompts too:

- **Only `agents/<engine>/` names its engine,** its flags, files or session ids, and no engine uses another's folder.
  The binary names only their crates. This is what keeps engines alike and lets the person choose. If the server needs
  to know something about an engine, the contract in `crates/engine` lacks something: add it there, for every engine.
- **Only `crates/host` names Herdr,** and it speaks to the core alone, since nothing may need the Herdr app. Agents and
  adapters never know that it is there.
- **Only `crates/store` uses SQLite,** so each fact has one write path.
- **`crates/domain` has no dependency,** so every rule is tested without a server, a clock or a database.
- **`crates/store` and `crates/host` never depend on each other.** What touches the machine stays behind one small
  boundary, and the server joins the two.
- **Tests start Hopper, the core and the system's services only through `Apart`, `Rig` or `Home`**
  (`crates/host/rig/src/apart.rs`, and `web/tests/real/apart.ts` for the web app). These give a program an
  environment of the test's own, so it cannot find the real ones.

How we write code:

- Make a wrong state impossible to write down before you write a check for it.
- Callers name an action, such as `claim`, and never the state they believe a thing is in: it may have moved since.
- Each fact is written in one place, in one transaction, with its change record. The live feed is read from those.
- A refusal says what to do next. It never repeats text that someone else wrote.
- A release is out, so the store and `settings.json` that the last one wrote must still open after an upgrade. Beyond
  that, write no shim for an old version unless a decision says so.
- Sizes and distances in a style file hang on a named value of `web/src/styles/look.css`, because the person can change
  text size and spacing.
- British spelling in prose. Lines up to 120 characters in prose, 100 in Rust. TypeScript uses pnpm.
- `Floor`, one run of a Foreman, is a word for the code only. People read "Foreman".

## Working here

1. **Read the decisions of the area first,** before you change how something behaves. They say why it is so, and what
   was tried and dropped: [the index](references/decisions/README.md) lists them by folder.

   A decision is a choice about how Hopper behaves or is built that had a real alternative, that the code does not
   explain by itself, and that somebody would undo or propose again without knowing the reason. Its file says what was
   chosen, what else was weighed, why, and what it costs. Not a decision: a rule for working here, which is in this
   file; how something works, which the code says first and `references/` in its core elements; the record of a trial,
   which is with what it supports; and what is not settled.
2. **A bug fix starts with a test that fails.**
3. **Run the narrowest test for what you changed:** `cargo test -p hopper-store <name>`, or
   `pnpm exec vitest run <file>` in `web`. The pull request's build runs everything, and `make check`, which
   includes `make layout`, runs the same here.
4. **After changing `crates/protocol`, run `make wire`.** It writes the examples that the web app's types are checked
   against.
5. **`HOPPER_HOME` alone leaves you with the real port and the real terminals.** A try by hand needs all that `Apart`
   sets for a test (`crates/host/rig/src/apart.rs`).
6. **The tests call no real model, and a try on one is never assumed.** Before the first, ask the developer you
   work for which model, which sign-in and what may be spent. An Operator asks its Foreman, who asks them. The answer
   is kept as a standing rule for the worksite.
7. **Work on a branch,** never on main. One coherent piece for each pull request, with the tests that cover it. It is
   squash-merged once its check is green. Never weaken a test, skip a check or change the branch rules to get there.
8. **This repository is public.** Keep the names of machines, people and private projects out of it.
9. **A release and a package must be authorised by the repository owner.** Pushing a tag makes a release, so push none
   without it.

## Where more is

| Your question | Read |
| --- | --- |
| Why is it like this, and was something else tried? | [references/decisions](references/decisions/README.md) |
| How do the parts work together? | [references/architecture.md](references/architecture.md) |
| What does this word mean? | [references/glossary.md](references/glossary.md) |
| How do I write or run a test, or try the web app? Why did one fail? | [references/testing.md](references/testing.md) |
| What does a route take and answer? | [references/api.md](references/api.md) |
| What do an engine and the server say to each other? What keeps an agent from waiting unseen? | [references/engines.md](references/engines.md) |
| What does Hopper set in omp, and what happens without it? | [references/omp-settings.md](references/omp-settings.md) |
| How is a release made? | [references/releasing.md](references/releasing.md) |

`references/` is for agents. `docs/` is for people who use Hopper.
