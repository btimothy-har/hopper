# Releasing

A release and a package wait for the owner's yes ([decision 113](decisions/113-a-release-waits-for-the-owners-yes.md)).
What the tag starts, and how to build the same files without publishing, is under "Releases" in
[AGENTS.md](../AGENTS.md#releases). This has what that leaves out.

## The notes

The notes of a release are in `docs/releases/<version>.md`, from 0.2.0 on. Write them in the pull request that the
owner says yes to: the file, as it is, is the notes of the draft. They open with what the release does and whether
anything has to be done after upgrading, then list changes by part of the product, each marked `[new]`, `[changed]`,
`[removed]` or `[fixed]` with its pull request, then the known gaps, and end with how to install and check it.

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

No record in the repository says that this was done on such machines. 0.1.0 was installed in a clean Linux container on
arm64, and an upgrade from release files while a ticket was worked on was tried there and on a Mac that was not clean.
