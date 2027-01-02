# Releasing

A release and a package must be authorised by the repository owner, each one anew: a yes to one is none to the next. That
holds for agents and for people. What is published under a tag is installed by `hopper upgrade` on machines that are not
ours to change back.

## What a tag starts

A tag makes a release, and only the owner decides on one. Pushing `v<version>` starts `.github/workflows/release.yml`:

1. The tag has to be a commit of main and the version in `Cargo.toml`, and `docs/releases/<version>.md` has to say
   what is in it and how to install it ([the notes](#the-notes)).
2. `make release` builds the file for macOS on Apple silicon and for Linux on x86-64 and arm64, each on its own kind of
   machine. `SHA256SUMS` covers all three.
3. It signs where the files come from, and makes a draft release with them and that file as its notes. Nothing is
   public until the owner publishes the draft. `scripts/install.sh`, which `hopper upgrade` runs too, takes the newest
   release that is public.

`gh workflow run release.yml` builds the same files, keeps them for a week and publishes nothing. To try them, serve
their folder and point `HOPPER_RELEASES` at it.

## The notes

The notes of a release are in `docs/releases/<version>.md`. Write them in the pull request that the
owner says yes to: the file, as it is, is the notes of the draft. They open with what the release does and whether
anything has to be done after upgrading, then list changes by part of the product, each marked `[new]`, `[changed]`,
`[removed]` or `[fixed]` with its pull request, and end with how to install and check it.

When a release changes the Foreman's prompt, "After upgrading" also says that a Foreman on Claude Code takes it up when
its conversation is next summed up after the Restart, and at once with `/compact` in its terminal (decision 94).

What went wrong, or still does, is one of three:

- **An incident** is harm that got out of the person's hands, in one of four ways. The owner is told at once, before any
  notes are written, and in the notes it stands at the top, with what to do.
  - Something of theirs left the machine for a place that they did not choose. It counts as having left when it could
    leave without the person doing anything, as in a backup, a synced folder or a record that is passed on.
  - Somebody else could get in: past the sign-in, or through a port that answered beyond the machine.
  - The store, or something of theirs that Hopper does not manage, such as their files and repositories, was destroyed
    or changed.
  - A release file was not what was built.
- **A bug** is everything else that was wrong: it stayed on the machine and can be put right. It is a `[fixed]` line in
  its area, in plain words.
- **A known gap** is what is not right yet. It stays out of the notes: it is in the decision of its area as a known
  limit, or in a ticket.

A release that is published under a person's name ends with a line that says who has seen its notes, and that line is
not in the file. After the workflow has made the draft and before the owner publishes it, the Foreman adds the line to
the draft's notes and changes nothing else.

Copy that last section from here. Nothing in it changes with the version.

````markdown
## Install or upgrade

Install it, or bring yours up to date with `hopper upgrade`. Both check the download first:

```sh
curl -fsSL https://raw.githubusercontent.com/btimothy-har/hopper/main/scripts/install.sh | sh
```

To check a file that you downloaded yourself:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
gh attestation verify hopper-macos-aarch64.tar.gz --repo btimothy-har/hopper
```
````

`node scripts/release-notes.mjs <version>` prints the notes that a draft would get, and fails when the file is missing
or has no heading "## Install or upgrade". The workflow runs it before it builds anything, on a tag and when started by
hand, for the version in `Cargo.toml`. So a new version there needs its notes before either.

## What the installer does

`scripts/install.sh` checks what it downloaded against `SHA256SUMS` and refuses a Mac with an Intel processor. Then the
downloaded program installs itself, unless `hopper upgrade` ran the script and it is the version that is there already.

## Trying a release on clean machines

On a clean Mac and a clean x86-64 Linux machine, with only the binary, Herdr's core and an engine:

1. Install from the release.
2. Run a ticket.
3. Upgrade to a test version while an agent works, and lose nothing.
4. Uninstall, and leave only the data.
