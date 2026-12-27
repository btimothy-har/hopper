---
status: active
areas: [crates/host/src/git, crates/server, web]
---

## 43. Set-up commands for working copies are in `settings.json`

`setup` maps a worksite to a command, such as `{"/work/shop": "pnpm install"}`. It runs in every new working copy, and
in a Foreman's checkout when that is made (decision 69). The command runs on the person's machine with their
environment. It is set in the file, or on the settings' Worksites tab by a signed-in browser, by the owner's decision: a
browser is signed in only with a link or a code made at the machine's own terminal, and a signed-in browser can already
have agents run commands there.
