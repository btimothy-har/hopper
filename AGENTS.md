# Working in this repository

For people and agents alike. What you need to change Hopper is in `references/`; `docs/` is for people who use it.

- Before you change how something behaves, read the decisions of that area: [the index](references/decisions/README.md).
- Writing or running tests, trying the web app by hand, or a test fails: [references/testing.md](references/testing.md).
- Changing how the parts fit, or a word you do not know: [references/architecture.md](references/architecture.md).
- Anything to do with a release: [references/releasing.md](references/releasing.md).

## Where things go

- **A rule** goes in `crates/domain`, as a pure function. Pass in the time, the random bits and the facts.
- **A query or a table** goes in `crates/store`, and only there. A table change is a new numbered migration.
- **A request or response** goes in `crates/protocol`. Use the domain's types for ids and states.
- **Anything that touches the machine** goes in `crates/host`: git, processes and Herdr. It never sees the database.
- **What every engine shares** goes in `crates/engine`: the contract with the server, the agents' tools, the code rules
  and skills, and the scripted engine for tests.
- **Anything about one engine** goes in `agents/<engine>/`.
- **The HTTP API, sign-in, the live feed and running the agents** go in `crates/server`.
- **The command line, install and upgrade** go in `crates/hopper`, the one binary.
- **A screen** goes in `web`.
- **A size or distance in a style file** hangs on a named value of `web/src/styles/look.css`, which the settings of a
  browser turn. A test says which one does not.

## Boundaries that `make layout` checks

- Only an engine's own folder in `agents` names it, its flags, file paths or session ids. The binary links the engines,
  and says no more than the names of their crates. If the server needs to know something about an engine, the seam is
  missing a word: add the word, not the engine. No engine's folder uses another's.
- Only `crates/host` names Herdr, and it speaks to Herdr's core alone. Nothing may need the Herdr app.
- Only `crates/store` uses SQLite.
- `crates/domain` builds with no dependency.
- `crates/store` and `crates/host` never depend on each other. The server joins them.
- A test starts Hopper, the core and the system's services only through `Apart`, `Rig` or `Home`
  (`crates/host/rig/src/apart.rs`, and `web/tests/real/apart.ts` for the web app), so that it never reaches those of
  whoever runs it.

## How we write code here

- Make a wrong state impossible to write down before you write a check for it.
- Callers name an action. They never send the state they believe something is in.
- One write path for each fact, in one transaction, with its change record.
- Refuse in words that say what to do next, and never repeat back text that someone else wrote.
- A bug fix starts with a test that fails.
- A release is out. The store and `settings.json` that the last release wrote still open after an upgrade. Beyond that,
  no shim for an old version unless a decision says so.
- British spelling in prose. Lines up to 120 characters in prose, 100 in Rust.
- TypeScript uses pnpm.
- `Floor` is said only in the code: people read "Foreman".

## Trying it

- Run the narrowest test for what you changed, such as `cargo test -p hopper-store <name>`, or
  `pnpm exec vitest run <file>` in `web`. The pull request's build runs everything, and `make check` runs the same here.
- After changing `crates/protocol`, `make wire` writes the examples that the web app's types are checked against.
- **Without touching a real store:** `export HOPPER_HOME=$(mktemp -d)`, and the same folder in every terminal that runs
  `hopper`.

## Pull requests

- Work on a branch. Nothing is pushed to main directly, and a PR is squash-merged once its check is green.
- One coherent piece per PR, with the tests that cover it.
- Never weaken a test, skip a check or change the branch rules to get one through.
- Releases and packages wait for the owner's yes: a tag makes a release.
- This repository is public. Keep names of machines, people and private projects out of it.
