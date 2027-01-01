# Hopper

Hopper is an autonomous software factory for your own machine. It takes work from a conversation to a merged pull
request, with a crew of coding agents that plan, build and check each change.

- **One conversation.** Give it work and follow along in the browser or the terminal.
- **Parallel by default.** Agents work side by side, each in its own copy of the repository.
- **Verification engineering first.** Every plan settles how the work will be proven before it is built, then a fresh
  pair of eyes proves it.
- **Headless.** It runs Claude Code or omp with the models you choose, and keeps going when you close the browser.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/btimothy-har/hopper/main/scripts/install.sh | sh
```

On macOS with Apple silicon and on Linux, this checks the download, puts `hopper` in `~/.local/bin` and starts its server,
now and at every login. `hopper upgrade` brings it up to date, and [says
which agents to restart](docs/upgrading.md). It needs git, Herdr's core, and Claude Code or omp signed
in. Herdr's core is the program that keeps the agents' terminals, and has an installer of its own:

```sh
curl -fsSL https://releases.herdr.dev/core/install.sh | sh
```

On Linux, the install also turns on lingering (`loginctl enable-linger`), so that Hopper goes on when you log out and
starts after a reboot. Where you may not do that yourself, it ends with the command for an administrator.
`hopper uninstall` leaves lingering on, since other services of yours may need it: `loginctl disable-linger` turns it
off.

Hopper starts with Claude Code, signed in on that machine (`claude auth login`). To use omp, choose it under Settings in
the web app, for each worksite that is there and for those you add later. A Hopper from before 0.6 keeps the engines it
had, and Settings shows them as chosen. Claude Code asks once whether you trust a repository, and its agents wait at
their terminals until you answer. To answer beforehand, open the repository in Claude Code yourself.

### From source

Building needs Rust (`rustup`), Node 22.12 or newer and pnpm.

```sh
git clone https://github.com/btimothy-har/hopper
cd hopper
make build
export PATH="$PWD/target/release:$PATH"
hopper serve
```

## Quick start

From the repository to work on. After a build from source, use a second terminal with the same `PATH`:

```sh
hopper web     # opens the web app, signed in
hopper open    # or work with it in the terminal
```

### Routines

Tell the Foreman what to do at a set time, such as "every morning at 8, look at the open pull requests, the board and
anything that got stuck". It does so on those days without being asked again, and posts in the channel only when there is
something you should know. Each routine is under Settings, Worksites, where you can switch it off or take it away.

## Documentation

- [Reaching Hopper from another device](docs/other-devices.md): a phone, another computer, a machine without a screen
- [Moving a worksite to another machine](docs/moving-a-worksite.md): export it to one file and import it there
- [When a repository was moved or renamed](docs/a-moved-repository.md): tell Hopper its new folder
- [Architecture](references/architecture.md): the design
- [Decisions](references/decisions/README.md): why it works the way it does
- [Working on Hopper](AGENTS.md): layout, boundaries and how the code is written

## Licence

MIT
