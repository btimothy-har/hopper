---
status: active
---

Deleted for tidiness, in commit d66c0d8, and not because anything changed.

## 79. Boathouse is called Hopper, and its parts have the names of a workshop

The owner chose the names. Everything in the repository uses them, from the database to the prompts.

| Before | Now |
| --- | --- |
| Boathouse, `boathouse` | Hopper, `hopper` |
| Dock | Floor |
| Dockmaster | Foreman |
| Skipper | Operator |
| Boat, branches `boat/` | Job, branches `job/` |
| Float plan | Plan |

- **The decisions above keep the words they were made in,** the owner's too, and so do the names of files, settings and
  tests in them. The table says what each is called now.
- **Ticket, scratchpad, Checker and place stay.** So do `crew` and `fleet`, which only name modules in the code.
- **Nothing reads the old names.** No version was released, so the migrations have the new ones from the first on, and
  a store, a settings file or an agent of a Boathouse build is not taken over. Its home folder and its service have
  other names, and Hopper leaves both alone.
- **A Job is not a background job,** which the engines have too, nor one of GitHub's. In prose it has a capital, and the
  agents' tools say "a job" for nothing else.
- The owner renamed the repository on GitHub afterwards. Only `scripts/install.sh` reads its address.
