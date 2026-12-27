# Releasing

A release and a package wait for the owner's yes ([decision 113](decisions/113-a-release-waits-for-the-owners-yes.md)).
What the tag starts, and how to build the same files without publishing, is under "Releases" in
[AGENTS.md](../AGENTS.md#releases). This has what that leaves out.

## The notes

The notes of a release are in `docs/releases/<version>.md`, from 0.2.0 on. They open with what the release does and
whether anything has to be done after upgrading, then list changes by part of the product, each marked `[new]`,
`[changed]`, `[removed]` or `[fixed]` with its pull request, then the known gaps, and end with how to install and check
it.

`.github/workflows/release.yml` does not read that file: the notes of its draft say only how to install and check the
release. Replace them by hand with the file's text before the draft is published.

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
