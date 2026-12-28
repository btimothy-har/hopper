---
status: active
areas: [crates/hopper, crates/host/src]
---

## 126. The install on Linux turns lingering on, and uninstall leaves it on

A person's systemd services stop at their last logout and do not start at boot, unless the person "lingers". On a machine
that nobody sits at that would take Hopper and its agents down. So every install on Linux turns lingering on, on a
desktop too, and also with `HOPPER_HOME` set, which may well be a real Hopper.

- **It never asks for a password.** systemd lets a person linger without an administrator, through polkit. Where polkit is
  missing or says no, the install still succeeds and ends with the one command for an administrator. A prompt in the
  middle of an install, or of an upgrade, was not wanted.
- **Uninstall leaves it on** and says how to turn it off. Lingering is for the whole account: other services of the
  person, and their terminals in Herdr's core, may depend on it, and Hopper cannot know. Turning off only what Hopper
  turned on was weighed: something set up since may rely on it by now.
- **Tests stand in for `loginctl`** (`crates/host/rig/on-path`), so none of them changes the account of whoever runs
  them. A variable that tells the install to leave lingering alone was weighed: it is a switch in the product for tests.

**What it costs:** an account that lingers keeps running whatever else it has enabled, also after Hopper is gone.
