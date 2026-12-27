# Working in this repository

For people and agents alike. `make check` must pass before you push.

Start with [references/architecture.md](references/architecture.md): how the parts fit, and what Hopper never guesses.
[references/testing.md](references/testing.md) has what the tests need, and their traps.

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

`crates/store` and `crates/host` never depend on each other. The server joins them.

## Checking and trying it

The tests need Chrome or another browser of its family. CI runs what `make check` does on Linux, in two jobs, and
Rust's tests and the browser's on macOS too: [references/testing.md](references/testing.md#what-ci-runs)
says what runs where. Parts of it, and more:

```sh
make layout  # only the boundaries between the folders
make web     # only the web app
make adapter # only the engines' adapters
make engines # the engines' tests with the real programs. CI runs it when a pin moves
make build   # the binary with the web app inside, in target/release/hopper
make release # the release file for this machine, in target/release-files. Uploads nothing
make wire    # after changing crates/protocol: the examples the web app's types are checked against
make linux   # from a Mac: what CI's Linux jobs run, in a container, with the core and the service required
make linux-clean # removes what `make linux` keeps
```

- **What fails on Linux only, from a Mac:** `make linux` shows it here, without a pull request and its wait, such as a
  red Linux job, or work on the login service under systemd, which a Mac cannot run. It needs podman:
  [references/testing.md](references/testing.md#linux-from-a-mac)
  says what it covers and what it leaves on the disk.
- **Without touching a real store:** `export HOPPER_HOME=$(mktemp -d)`, and the same folder in every terminal that runs
  `hopper`.
- **The web app while you change it:** `pnpm dev` in `web` uses the server at port 7430. Sign in with the link from
  `hopper link http://localhost:5173`. `pnpm prototype` there shows the app on made-up data.

## Pull requests

- Work on a branch. Nothing is pushed to main directly, and a PR is squash-merged once its check is green.
- One coherent piece per PR, with the tests that cover it.
- Never weaken a test, skip a check or change the branch rules to get one through.
- Releases and packages wait for the owner's yes.
- This repository is public. Keep names of machines, people and private projects out of it.

## Releases

A tag makes a release, and only the owner decides on one. Pushing `v<version>` starts `.github/workflows/release.yml`:

1. The tag has to be a commit of main and the version in `Cargo.toml`, and `docs/releases/<version>.md` has to say
   what is in it and how to install it ([the notes](references/releasing.md#the-notes)).
2. `make release` builds the file for macOS on Apple silicon and for Linux on x86-64 and arm64, each on its own kind of
   machine. `SHA256SUMS` covers all three.
3. It signs where the files come from, and makes a draft release with them and that file as its notes. Nothing is
   public until the owner publishes the draft. `scripts/install.sh`, which `hopper upgrade` runs too, takes the newest
   release that is public.

`gh workflow run release.yml` builds the same files, keeps them for a week and publishes nothing. To try them, serve
their folder and point `HOPPER_RELEASES` at it.

## Boundaries that `make layout` checks

- Only an engine's own folder in `agents` names it, its flags, file paths or session ids. The binary links the engines,
  and says no more than the names of their crates. If the server needs to know something about an engine, the seam is
  missing a word: add the word, not the engine. No engine's folder uses another's.
- Only `crates/host` names Herdr, and it speaks to Herdr's core alone. Nothing may need the Herdr app.
- Only `crates/store` uses SQLite.
- `crates/domain` builds with no dependency.

## How we write code here

- Make a wrong state impossible to write down before you write a check for it.
- Callers name an action. They never send the state they believe something is in.
- One write path for each fact, in one transaction, with its change record.
- Refuse in words that say what to do next, and never repeat back text that someone else wrote.
- A bug fix starts with a test that fails.
- No shims for old versions until something has shipped.
- British spelling in prose. Lines up to 120 characters in prose, 100 in Rust.
- TypeScript uses pnpm.

## Glossary

| Word | Meaning |
| --- | --- |
| Worksite | A repository, or a folder in one, that tickets belong to |
| Floor | One run of a Foreman over a worksite. Only the code says it: people read "Foreman" |
| Foreman | The agent that files, orders and hands out tickets |
| Job | One piece of work with its own copy of the repository |
| Operator | The agent in a Job |
| Blueprint | How an Operator does its work: the steps, and what has to hold after each. Not an engine's plan mode |
| Checker | The agent that checks a Job's work |
| Scratchpad | The notes of a worksite's Foremen, kept from one to the next |
| Human | You, on the wire |

Branches that Hopper makes start with `job/`.
