# Releasing

A release and a package wait for the owner's yes ([decision 113](decisions/113-a-release-waits-for-the-owners-yes.md)).
What the tag starts, and how to build the same files without publishing, is under "Releases" in
[AGENTS.md](../AGENTS.md#releases). This has what that leaves out.

## Before the tag

- The version is the one in `Cargo.toml`.
- Its notes are in `docs/releases/<version>.md`. The ones there open with what the release does and whether anything
  has to be done after upgrading, then list changes by part of the product, each marked `[new]`, `[changed]`,
  `[removed]` or `[fixed]` with its pull request, then the known gaps, and end with how to install and check it.

## After the tag

`.github/workflows/release.yml` makes a draft whose notes say only how to install and check it. Replace them by hand
with `docs/releases/<version>.md`. The owner reads the draft and publishes it. `scripts/install.sh` then takes it, since
it downloads the newest release that is public. It has files for macOS on Apple silicon and for Linux on x86-64 and
arm64, and none for a Mac with an Intel processor.

## Trying a release on clean machines

On a clean Mac and a clean x86-64 Linux machine, with only the binary, Herdr's core and an engine:

1. Install from the release.
2. Run a ticket.
3. Upgrade to a test version while an agent works, and lose nothing.
4. Uninstall, and leave only the data.

This has not been done on such machines. 0.1.0 was installed in a clean Linux container on arm64, and an upgrade from
release files while a ticket was worked on was tried there and on a Mac that was not clean.
