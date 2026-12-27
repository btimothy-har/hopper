# Handover

Where the work stands and how to carry on. Update it in the PR that changes it, and delete it at launch. The plan is in
[plan.md](plan.md) and reasons are in
[the decisions](../references/decisions/README.md).

## Where it stands

Phases 1 to 5 are built, and so are install, upgrade and uninstall. Releases 0.1.0 and 0.2.0 are public, by the owner's
decision ahead of the end of phase 6, acceptance, which is under way. Release 0.2.1 is prepared: its version is set and
its notes are in [releases/0.2.1.md](releases/0.2.1.md). [AGENTS.md](../AGENTS.md) says what goes in each folder.

| Tried | Where |
| --- | --- |
| The tests that end phases 1 and 2, and phase 3's on the agents' side | macOS on Apple silicon and Linux on arm64, with real omp on a stand-in model |
| The tests that end phases 3 to 5 in a browser, and working from a terminal | macOS only, the browser ones with the fake engine |
| An upgrade from release files while a ticket is worked on | A clean Linux container on arm64, and a Mac that was not clean |
| Tickets from filed to merged on a real model, the last one typed in a terminal | macOS, on DeepSeek V4.1 Flash and Sonnet 5.6, in repositories without GitHub |

Claude Code and omp are both supported, and the settings say which one does what. Each passes its tests on a stand-in
model, also in the built server. Left for Claude Code: a word that tells an adapter to stop a turn, since its Stop holds
back posts until a person types.

Nobody has seen an agent merge a real pull request yet, with a build and a protected branch.

The web app has the design that the owner settled on a prototype (decision 85): the person talks to Foremen in channels,
and reads the rest.

Files can go with a post (decision 88). The older posts of a channel are folded into a summary for its Foreman
(decision 91). One Foreman on DeepSeek V4.1 Flash answered from such a summary. A fold that fails was only seen with
stand-in models.

A channel has a summary for the person too (decision 113). The server writes it and the web app can read it, and no page
shows it yet. It was tried on made-up channels with one model, and on no real channel.

Agents of both engines are told of the code rules in `crates/engine/rules` (decision 89). In Claude Code an edit
waits for Haiku, 1 to 3 seconds in ten edits on the real model. They have five skills and a devil's advocate as
well (decision 90). No real model has used those here yet. Rules on engineering in general wait for the
talk about prompts.

## Next step

Release 0.2.1: the tag, once the owner has said yes to its commit, and then the draft that the owner publishes.

- **How notes reach a release:** `release.yml` writes only how to install and check it. After the tag, the draft's notes
  are replaced by hand from `docs/releases/<version>.md`. Making the workflow read that file is open.

Then the acceptance checklist in [plan.md](plan.md). Still open there: a planted bug on a real model (2),
the night (3), the guesses (4), a real phone (5) and the owner's try (9). Item 6 passes with trial
versions.

Then what is left of the release checklist: a ticket and an upgrade while an agent works, from the release, on a clean
Mac and a clean x86-64 Linux machine. 0.1.0 itself was installed in a clean container on arm64 only. How a release is
made is under "Releases" in [AGENTS.md](../AGENTS.md).

## What the owner settled

What a decision records is in [the decisions](../references/decisions/README.md). These hold beside it:

- **Publishing or releasing anything needs a separate yes.**
- **Runs on a real model use DeepSeek through OpenRouter,** and no dearer model without asking.
- **MCP servers and omp extensions are not loaded** for Hopper's agents, for now. They are meant to be allowed
  later, and how is still open: both can open a dialog that waits for ever, and no setting limits it. Skills, rules,
  sign-ins and models stay the person's, beside Hopper's own skills and rules.

## Lanes

Three sessions can work at once, each in its own worktree and branch. A lane changes only the folders it owns.

| Lane | Owns |
| --- | --- |
| 1. Storage and server | `crates/domain`, `crates/protocol`, `crates/store`, `crates/server`, `crates/hopper` |
| 2. Web app | `web` |
| 3. Headless agents | `crates/host`, `crates/engine`, `agents` |

| Shared file | Who changes it |
| --- | --- |
| `crates/protocol`, `docs/api.md` | Lane 1 only. The others open an issue or ask |
| `web/src/wire.ts`, `web/tests/wire` | Lane 1, in the same PR as the shape, after `make wire` |
| `crates/store/migrations` | Lane 1 only. Each change is a new number, so that today's data still opens |
| Root `Cargo.toml` | Any lane, for its own crate and dependencies only |
| `Cargo.lock`, `pnpm-lock.yaml` | Never merge by hand. Take main's copy and run the tool again |
| `Makefile`, `.github/workflows`, `scripts` | Lane 1 |
| `README.md`, `AGENTS.md`, `docs` | Any lane, for its own part, in the PR that makes it true |

Merge main into your branch before you ask for a merge. Two green PRs can still break each other.

## Tests that skip themselves

The check on a PR and on main has Herdr's core and a login service, on Linux and on macOS, and requires both. It has no
omp and no Claude Code, so the tests that need one skip themselves there. Run those by hand. So do the tests on your own
machine that need something it lacks. These settings turn a skip into a failure:

| Needs | Run |
| --- | --- |
| Herdr's core | `HOPPER_REQUIRE_CORE=1 make test` |
| Claude Code | `HOPPER_REQUIRE_CLAUDE_CODE=1 make test`, with the first one for the built server |
| omp | `HOPPER_REQUIRE_OMP=1 make test`, with the first one for the built server |
| launchd, or systemd that runs for the user | `HOPPER_REQUIRE_SERVICE=1 make test`. On Linux it needs `XDG_RUNTIME_DIR` |
| Herdr's core, in a browser | `HOPPER_TEST_CORE=$(which herdr-core) pnpm check:real` in `web` |
| A machine that nobody sits at: the tests of a rig's port that listen on all addresses | Only CI, by its `CI`. Do not set it on your own machine, where the firewall would ask you |

## What CI runs

| Job | On | Runs |
| --- | --- | --- |
| `linux-rust` | Linux | `make check-rust`: layout, format, lint and all of Rust's tests. `make engines` when a pin moved |
| `linux-web` | Linux | `make check-web`: the web app, with its browser tests against the built server, and the adapters |
| `macos` | macOS | All of Rust's tests, the slow programs at once, and the browser tests with a core at the desktop size |
| `check` | Linux | Passes when both Linux jobs did. The branch rules and `pins.yml` name it |

`macos` is not part of `check`, so it shows red and does not block. Making it a required check is the owner's step, once
it has stayed green for a while. To see how a branch does on a platform that you do not have, open a PR, or run
`gh workflow run ci.yml --ref <branch>`, which runs the engines' tests too.

`make engines` runs the tests of every engine, where all of these have to be there. CI does that with exact versions,
the pins in `agents/*/pinned` and `crates/host/pinned`, on each PR that moves one. By hand: `gh workflow run ci.yml`,
with `--ref` for a branch. On your own machine it runs with whatever is installed.

Dependabot looks for newer versions every day and opens a PR for each program. One that is green merges itself. One that
is red stays open and shows what the new version broke, while main keeps the old pin. Fix it on that PR's branch. A pin
decides only what is tested: Hopper runs the version that is on the person's machine.

They start a core of their own, use homes of their own and never call a real model. A core, agents and settings that are
there already are left alone, also on the machine that runs the Hopper you work with:

- **One way to start a program.** Hopper, the core and the system's service manager start from an empty environment. It
  is `Apart` that builds it from the test's own folder: `crates/host/rig/src/apart.rs`, and for the web app
  `web/tests/real/apart.ts`. Only `PATH` is inherited, and on Linux `XDG_RUNTIME_DIR` where a test needs systemd. The
  core has a name of the test's own there. What was checked cannot be changed before the program starts.
- **A fence around it.** `make layout` refuses a test that starts one of them in another way: by name, by path or
  through a shell. It reads text, and does not see a start that is hidden: in an alias of git, behind `env`, by a name
  that is put together from parts, or in a function of the product.
- **What leads out is refused.** A home, a folder for state or a socket outside of the test's folders stops the test
  before a program starts, and so do settings that name no port, since a server would then take 7430.
- **The end of a test.** `crates/host/rig/keeper.sh` stops the core when a test ends, also when it is killed, and waits
  until its process is over: a core answers that it stopped a moment before that. It refuses an environment that is not
  the test's own as well. A core that the test did not tell of is stopped too, if its socket is in the test's folders.
  On Linux a test with the login service shares the person's folder for sockets, and there the keeper leaves such a
  core.
- **No core at all.** The binary's tests, and the web app's without a core, have only git and `/usr/bin:/bin` on the
  `PATH`. In the web app's, that holds for a login shell too. The binary's install tests have the keeper with no core:
  also when such a test is killed, it uninstalls what was installed and removes the folder.
- **An engine's folder.** An engine may leave a helper that writes there after its session. The end of a test ends
  whatever still uses the folder, and then removes it. The rig holds on to it until the core has stopped.

- **Another binary:** `HOPPER_BINARY=… pnpm exec playwright test -c playwright.real.config.ts` in `web`.
- **An upgrade between two releases on a clean machine:** put the test program of `hopper-omp` there, and set
  `HOPPER_TEST_BINARY` and `HOPPER_TEST_UPGRADE` to the two programs.
- **An omp session takes about 0.7 GB.** On a machine that runs out, omp stands still and looks like a deadlock. With
  8 GB, run the tests of `hopper-omp` with `-- --test-threads=2`.
- **An omp installed with Nix can stand still at its start,** `omp --version` too. bun lists every folder above the
  program, and `/nix/store` may have more than 100,000 entries. Many omps at once then wait for minutes, and most of the
  tests fail with an empty terminal or `no terminal yet`. Put a copy of omp and bun outside `/nix` first on the `PATH`,
  and make the copy writable (`chmod -R u+w`), or clear the store.
- **Some host tests skip all or part of themselves as root,** because root ignores folder permissions. Run them as a
  normal user too.
- **Don't run `make web` and `make test` at the same time.** Both build `target/debug/hopper`, and a test that starts
  it meanwhile finds no file.

## Linux from a Mac

`make linux` runs in a container what the two Linux jobs of [What CI runs](#what-ci-runs) run: `make check-rust` and
`make check-web`, one after the other, with their build settings. Herdr's core and a login service are there and
required, and the browser tests run with the core. It works from any working copy, a Job's too: what git does not ignore
is copied in, with what is not committed yet. No folder of the Mac is shared into the container, so nothing in it reaches
the real store, core or login service.

It needs podman, with its machine running on a Mac (`podman machine init`, then `podman machine start`). It was not
tried with Docker.

- **Memory:** a run takes up to about 4 GB, and two side by side nearly all of a machine with 8 GB. On one with less,
  or for more at once, give it more: `podman machine set --memory`, while it is stopped.
- **Time:** on the Mac it was tried on, about two minutes, and two side by side two and a half each. The first run
  takes about three, since it builds the image.
- **Not covered:** x86-64, unless the machine is one, and macOS. The engines' tests with the real programs skip, as in
  CI's check of most PRs: the container has no omp and no Claude Code. Those are `make engines`.

**What stays on the disk** is the same for every working copy, and `make linux-clean` removes it:

| Kept | Size | What it is |
| --- | --- | --- |
| The image `localhost/hopper-linux` | 2.1 GB | Rust, Node, git, a browser and the pinned core. Built anew when one of their versions changes, and the old one is removed |
| The volume `hopper-linux-cache` | 0.25 GB | What cargo and pnpm downloaded. It grows as dependencies move on |

Two working copies that build the image at once make two for a moment, and the spare one is removed when the last of
their runs ends.

The container and the build output in it are gone after each run, also one that failed or was stopped with Ctrl-C. A
run whose script was killed outright ends by itself within an hour. After a Ctrl-C while the image is built, the build
may go on for a few minutes in podman's machine, and then its container is gone. The base image, `debian:trixie-slim`
of about 100 MB, is left, since others may use it.

## Traps

- **Claude Code on a Mac starts `caffeinate` and ends it when it sees fit,** so it is no sign of whether an agent was
  left alone. Its tests name it to the rig with `comes_and_goes`. Do that for any such helper of an engine.
- **Notify after the commit, and read the feed from the table.** Events sent from memory could arrive the wrong
  way round.
- **A timeout has to stop the whole process group.** If only the program is stopped, its children go on writing into
  a folder being removed. In a container without an init process, dead children linger and the stop takes its full
  grace period. That is why that test sets a short one.
- **macOS's temporary folder is behind a link,** so paths that git reports can differ from the ones a test made. It is
  also long, and a socket's path may have 103 bytes.
- **A plain `cargo update` moves every version.** Update one package at a time.
- **Cargo builds examples only when all of a crate's tests are asked for,** so the binary's tests build the fake engine
  themselves.
- **Listen in `useLayoutEffect`, not in `useEffect`.** The second one starts after the first paint, and an address that
  changed before it was missed.
- **The app may be open over plain HTTP from another machine.** `crypto.randomUUID` and `navigator.locks` do not exist
  there, although they do on `localhost`.
- **A browser may send a write again by itself** when a kept connection turns out dead before the first byte of an
  answer. Without a key, the second one meets what the first one did, so a refusal can follow a success.
- **Escape makes omp write waiting posts into the conversation without a turn to read them in.** They count for the
  next turn, whoever starts it.
- **Deleting a variable inside omp does not hide it from omp's shell,** which starts from the environment omp was given.
  Setting it to nothing does.
- **Claude Code puts a post that joins a turn in a message of the role `system`,** with a frame around it, and keeps it
  as an `attachment` in its file. A `queue-operation` there has the post too, before any agent read it.
- **The text in a program's state report is base64.** Herdr's core drops the whole report when it is anything else.
