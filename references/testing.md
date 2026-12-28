# Testing

How Hopper's tests run, what they need and what goes wrong. The comments in the `Makefile` say what the `make` targets
do. What is marked "seen once" was observed and has no line of code that makes it true: check it before you lean on it.

## Tests that skip themselves

The tests need Chrome or another browser of its family.

The check on a pull request and on main has Herdr's core on Linux and on macOS. The jobs that run Rust's tests require
it, and a login service. There is no omp and no Claude Code, so the tests that need one skip themselves, unless a pull
request moved a pin. Run those by hand. So do the tests on your own machine that need something it lacks. These settings
turn a skip into a failure, or run what is skipped without them:

| Needs | Run |
| --- | --- |
| Herdr's core | `HOPPER_REQUIRE_CORE=1 make test` |
| Claude Code | `HOPPER_REQUIRE_CLAUDE_CODE=1 make test`, with the first one for the built server |
| omp | `HOPPER_REQUIRE_OMP=1 make test`, with the first one for the built server |
| launchd, or systemd that runs for the user | `HOPPER_REQUIRE_SERVICE=1 make test`. On Linux it needs `XDG_RUNTIME_DIR` |
| Herdr's core, in a browser | `HOPPER_TEST_CORE=$(which herdr-core) pnpm check:real` in `web` |
| A machine that nobody sits at: the tests of a rig's port that listen on all addresses | CI and `make linux`, which set `CI`. Do not set it on your own machine, where the firewall would ask the person |

## What CI runs

`.github/workflows/ci.yml`:

| Job | On | Runs |
| --- | --- | --- |
| `linux-rust` | Linux | `make check-rust`: layout, the decisions, the test of the script for macOS, format, lint and all of Rust's tests. Then `make engines` when a pull request moved a pin, or when the workflow was started by hand |
| `linux-web` | Linux | `make check-web`: the web app, with its browser tests also against the built server, and the adapters |
| `macos` | macOS | All of Rust's tests with the slow programs at once (`make test-side-by-side`), and the browser tests with a core at the desktop size |
| `check` | Linux | Passes when both Linux jobs did. The branch rules and `.github/workflows/pins.yml` name it |

`macos` is not part of `check`, so it shows red and does not block. Making it a required check is the owner's step, once
it has stayed green for a while. To see how a branch does on a platform that you do
not have, open a pull request, or run `gh workflow run ci.yml --ref <branch>`, which runs the engines' tests too.

`make engines` runs the tests of every engine, where all of the programs have to be there. CI does that with exact
versions, the pins in `agents/*/pinned` and `crates/host/pinned`. On your own machine it runs with whatever is
installed.

Dependabot looks for newer versions of the pinned programs every day and opens a pull request for each. One that is
green merges itself. One that is red stays open and shows what the new version broke, while main keeps the old pin. Fix
it on that pull request's branch. A pin decides only what is tested: Hopper runs the version that is on the person's
machine, and refuses an engine that is older than the recipe's `OLDEST`.

## The web app while you change it

`pnpm dev` in `web` uses the server at port 7430. Sign in with the link from `hopper link http://localhost:5173`.
`pnpm prototype` there shows the app on made-up data, with no server.

## Hopper by hand, apart from the real one

`HOPPER_HOME` alone moves the store, the key and the settings. The port and Herdr's core stay the real ones. So give a
server that you start by hand what `Apart` gives one in a test (`crates/host/rig/src/apart.rs`): an environment with
nothing inherited but `PATH`, folders of its own, a core of its own and another port. From the repository, after
`make build`:

```sh
T=$(cd "$(mktemp -d)" && pwd -P)
mkdir -p "$T"/{h,t,s,c,d,e,r} "$T/hopper/config"
echo '{"port": 0}' > "$T/hopper/config/settings.json"
env -i PATH="$PWD/target/release:$PATH" SHELL=/bin/sh HOME="$T/h" TMPDIR="$T/t" XDG_STATE_HOME="$T/s" \
  XDG_CONFIG_HOME="$T/c" XDG_DATA_HOME="$T/d" XDG_CACHE_HOME="$T/e" XDG_RUNTIME_DIR="$T/r" \
  HOPPER_HOME="$T/hopper" HC_SESSION=try /bin/sh
```

In the shell that this opens, `hopper serve` takes a free port and says which. A second terminal needs the same `T` and
the same `env` line. An engine finds no sign-in there, since its home is empty. If an agent was started, end its core
with `herdr-core server stop`, in that shell only: in any other it is the real core. Then remove the folder.

## Linux from a Mac

`make linux` (`scripts/linux.sh`) runs in a container what the two Linux jobs run: `make check-rust` and
`make check-web`, one after the other, with their build settings. Herdr's core and a login service are there and
required, and the browser tests run with the core. It works from any working copy, a Job's too: what git does not ignore
is copied in, with what is not committed yet. No folder of the Mac is shared into the container, so nothing in it
reaches the real store, core or login service.

It shows here what fails on Linux only, without a pull request and its wait, such as a red Linux job, or work on the
login service under systemd, which a Mac cannot run. It needs podman, with its machine running on a Mac
(`podman machine init`, then `podman machine start`).

- **Memory, seen once:** a run takes up to about 4 GB, and two side by side nearly all of a machine with 8 GB. On one
  with less, or for more at once, give it more: `podman machine set --memory`, while it is stopped.
- **Time, seen once:** on the Mac it was tried on, about two minutes, and two side by side two and a half each. The
  first run takes about three, since it builds the image.
- **Not covered:** x86-64, unless the machine is one, and macOS. The engines' tests with the real programs skip: the
  container has no omp and no Claude Code. Those are `make engines`.

What stays on the disk is the same for every working copy, and `make linux-clean` removes it. The sizes were seen once:

| Kept | Size | What it is |
| --- | --- | --- |
| The image `localhost/hopper-linux` | 2.1 GB | Rust, Node, git, a browser and the pinned core. Built anew when one of their versions changes, and the old one is removed |
| The volume `hopper-linux-cache` | 0.25 GB | What cargo and pnpm downloaded. It grows as dependencies move on |

Two working copies that build the image at once make two for a moment, and the spare one is removed when the last of
their runs ends.

The container and the build output in it are gone after each run, also one that failed or was stopped with Ctrl-C. A
run whose script was killed outright ends by itself within an hour. After a Ctrl-C while the image is built, the build
may go on for a few minutes in podman's machine. The base image, `debian:trixie-slim`, is left, since others may use it.

## What a test must not touch

The tests start a core of their own, use homes of their own and never call a real model. A core, agents and settings
that are there already are left alone, also on the machine that runs the Hopper you work with:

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
  the test's own. A core that the test did not tell of is stopped too, if its socket is in the test's folders. On Linux
  a test with the login service shares the person's folder for sockets, and there the keeper leaves such a core.
- **No core at all.** The binary's tests, and the web app's without a core, have only git and `/usr/bin:/bin` on the
  `PATH`. In the web app's, that holds for a login shell too. The binary's install tests have the keeper with no core:
  also when such a test is killed, it uninstalls what was installed and removes the folder.
- **An engine's folder.** An engine may leave a helper that writes there after its session. The end of a test ends
  whatever still uses the folder, and then removes it. The rig holds on to it until the core has stopped.

## A try on a real model

No test needs one. To see how Hopper does on a real model, ask the developer before the first try which model, which
sign-in and what may be spent, and keep the answer as a standing rule for the worksite.

This is about what is spent while Hopper is worked on. What the person's own agents run on is in their settings.

## Writing a test

- **Take a port from the claim,** never a number that you chose: `Port::claim` in `crates/host/rig/src/port.rs`, and
  `claimPort` in `web/tests/real/port.ts`. Both hand out pairs from 20000 to 29999 and have to agree on the numbers. A
  server that nothing has to reach again takes `"port": 0`.
- **A listener of a test hangs up on whoever calls.** Some programs call each loopback port as it opens, and Node's
  `close` waits for every connection that it has taken, so a teardown could outlast its test (`web/tests/real/port.ts`).
- **A killed run has to leave nothing.** Start what runs on through `Rig`, `Home` or the web's keeper, which end it. The
  browser of a browser test is started by `web/tests/browser.sh`, which ends it when the test's process has gone. The
  tests of this are `crates/host/rig/src/killed.rs` and `web/tests/real/killed.spec.ts`.
- **The server starts one program at a time** (decision 109, `crates/host/src/run.rs`), since macOS can hand a pipe to a
  program that starts in that moment. A test that starts programs beside the runner can hold another test's pipe. The
  test of a killed server has a file of its own for this, `crates/host/tests/killed_server.rs`.
- **In an engine's test git does not guess who commits.** On a Mac it makes a name up, and on CI's Linux it refuses, so
  the test's home forbids it on both (`folder` in `crates/engine/fake/src/real.rs`). Name somebody where the test needs
  one.
- **Cargo takes a built program away for a moment** when it puts it there anew, also when there is nothing to build. Do
  not run `make web` and `make test` at the same time: both build `target/debug/hopper`, and a test that starts it
  meanwhile finds no file.
  So only one place in the tests runs cargo, `crates/host/rig/src/built.rs`, and `make layout` refuses another. With
  `HOPPER_TEST_ALL_BUILT=1` it builds nothing and takes what is there. `make test` sets that, and so does the test of a
  killed run for the run that it starts (`crates/host/rig/src/killed.rs`).
- **Once the first group of `make test-side-by-side` runs, nothing builds** (decision 120). The script builds everything,
  runs the built programs itself, and gives them a `cargo` that only fails and says why (`scripts/no-cargo`). At the end
  it fails when a built program was put there anew all the same, and names it. A new test program needs nothing for this.
  Not covered: a build that you start in the same working copy meanwhile, which only the end of the script notices, and
  tests that you run without `make`, where each test program builds for itself. Do not run two of those at once.
- **Cargo builds examples only when all of a crate's tests are asked for,** so without that word the tests build the
  fake engine themselves.

## Running them

- **Another binary:** `HOPPER_BINARY=… pnpm exec playwright test -c playwright.real.config.ts` in `web`.
- **An upgrade between two releases on a clean machine:** put the test program of `hopper-omp` there, and set
  `HOPPER_TEST_BINARY` and `HOPPER_TEST_UPGRADE` to the two programs.
- **An omp session takes about 0.7 GB,** seen once. On a machine that runs out, omp stands still and looks like a
  deadlock. So in `agents/omp/recipe` four tests run at once (`.cargo/config.toml` there), and two in CI. With 8 GB, use
  `-- --test-threads=2` too.
- **Seen once: an omp installed with Nix can stand still at its start,** `omp --version` too. bun lists every folder
  above the program, and `/nix/store` may have more than 100,000 entries. Many omps at once then wait for minutes, and
  most of the tests fail with an empty terminal or `no terminal yet`. Put a copy of omp and bun outside `/nix` first on
  the `PATH`, and make the copy writable (`chmod -R u+w`), or clear the store.
- **Some host tests skip all or part of themselves as root,** because root ignores folder permissions. Run them as a
  normal user too.

## When main has moved

- **Never merge `Cargo.lock` or a `pnpm-lock.yaml` by hand.** Take main's copy and run the tool again.
- **A change to the store's tables is a new numbered migration** in `crates/store/migrations`, so that the data of a
  release still opens. Two branches that took the same number: the second takes the next one.
- **Merge main into your branch before you ask for a merge.** Two green pull requests can still break each other.

## Traps

- **Claude Code on a Mac starts `caffeinate` and ends it when it sees fit,** so it is no sign of whether an agent was
  left alone. Its tests name it to the rig with `comes_and_goes`. Do that for any such helper of an engine.
- **omp loses an Enter that comes right after it says it is idle.** The text stays in its input, and nothing says so. A
  test that types presses Enter again until the turn begins. A post is not typed and does not get lost.
- **omp gives an extension 30 seconds for each event, and then goes on without it.** Only a `tool_call` that takes longer
  is blocked. So an adapter that waits for the server at the start holds nothing back after that (decision 122).
- **Notify after the commit, and read the feed from the table.** Events sent from memory could arrive the wrong way
  round.
- **A timeout has to stop the whole process group.** If only the program is stopped, its children go on writing into a
  folder being removed. Seen once: in a container without an init process, dead children linger and the stop takes its
  full grace period. The tests in `crates/host/src/run.rs` give a grace of their own.
- **On macOS the path of a socket may have 103 bytes,** and the usual temporary folder takes half of them. So a test's
  folders have short names.
- **macOS's temporary folder is behind a link,** so paths that git reports can differ from the ones a test made. It is
  also long, and a socket's path may have 103 bytes.
- **A plain `cargo update` moves every version.** Update one package at a time.
- **In the web app, listen in `useLayoutEffect`, not in `useEffect`.** The second one starts after the first paint, and
  an address that changed before it was missed.
- **The app may be open over plain HTTP from another machine.** `crypto.randomUUID` and `navigator.locks` do not exist
  there, although they do on `localhost`.
- **A browser may send a write again by itself** when a kept connection turns out dead before the first byte of an
  answer. Without a key, the second one meets what the first one did, so a refusal can follow a success.
- **Escape makes omp write waiting posts into the conversation without a turn to read them in.** They count for the next
  turn, whoever starts it.
- **Deleting a variable inside omp does not hide it from omp's shell,** which starts from the environment omp was given.
  Setting it to nothing does.
- **Claude Code writes the posts that wait into its conversation's file too,** before any agent read them. Only a `user`
  or an `attachment` line says that a post is in the conversation (`agents/claude-code/adapter/hooks/adapter.ts`).
- **Claude Code puts a frame around a post that joins a turn,** which `unframed` in
  `agents/claude-code/recipe/src/transcript.rs` takes off.
- **The text in a program's state report is base64** (`agents/omp/adapter/adapter.ts`). Seen once: Herdr's core drops
  the whole report when it is anything else.
