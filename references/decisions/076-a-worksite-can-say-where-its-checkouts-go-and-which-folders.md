---
status: active
areas: [crates/host/src/git, crates/server]
---

## 76. A worksite can say where its checkouts go, and which folders are in them

`copies` in `settings.json` has both, for a worksite's Jobs and its Foremen:

```json
{"copies": {"/work/shop": {"folder": "/big/copies", "only": ["libs/shared"]}}}
```

Two settings need no script of the person's, and the server keeps its promise that nothing is lost, because it still
makes and removes every checkout.

- **`folder` holds the checkouts of that worksite.** Saved patches stay with Hopper's own files, so changing the setting
  loses none. A Foreman's checkout that was made before stays where it is.
- **`only` adds to the worksite's own folder.** A checkout has both, and the files directly in the folders above them,
  as git's sparse checkout does it. Without `only` it has everything, also when the worksite is a folder in a
  repository.
- **git writes `extensions.worktreeConfig` into the repository for this,** the only thing here that touches the person's
  own configuration. It happens only for a worksite that sets `only`. Their own checkout keeps all its files.
- **The agent is told** that folders may be missing and how to bring one in, or it would take them for deleted. A
  Foreman reads it in its rules, and an Operator in the answer when it claims a ticket.
- What an agent writes outside those folders is saved and put back like everything else.
