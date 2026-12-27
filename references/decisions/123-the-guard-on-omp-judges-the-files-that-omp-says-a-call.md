---
status: active
areas: [agents/omp]
---

## 123. The guard on omp judges the files that omp says a call changes

An Operator's guard keeps the engine's own file tools in its copy (decision 47). On omp it looked at the `path` of a
call, and let everything through that began like an address. With omp 19.8.11 that missed most ways to name a file. In
omp's default edit mode the path stands inside the edit's text, so an ordinary `edit` of any file outside went through.
So did `write` to `[<path>#ABCD]`, `@<path>` and `:<path>`, `edit` on `file://<path>`, an edit that moved a file out,
and `conflict://1` for a conflict in a file outside.

- **The adapter asks omp's own `WriteTool` and `EditTool` which files a call changes,** and judges each by its real
  path. omp hands both to an extension, and `touchedFiles` answers without writing anything. Hopper repeats none of
  omp's rules about paths, since a copy of them would soon be out of date.
- **`local://`, `proc://` and `agent://` go through.** They are notes, jobs and messages, and no files of anybody's.
- **`ssh://`, `cfg://` and `vault://` are refused** as any file outside: another machine, omp's settings, the person's
  vault.
- **`conflict://` is always refused,** also for a file in the copy. omp finds the file only in the session's own state,
  which an extension does not reach. The number could be read out of what `read` answers, but a change in omp's wording
  or a wrong match would open the guard again. The refusal sends the agent to `edit` on the file's path. The price is
  one refused call when an Operator meets a conflict, since omp's `read` recommends the address, and the short forms
  such as `@ours` and `conflict://*`.
- **A call for which omp names no file is refused,** and the agent is asked for the path.
- **When omp cannot be asked, every change to a file is refused,** and the agent is told to end its turn and say so. An
  update of omp that takes these classes away stops an Operator's file tools where everybody sees it, and does not open
  the guard. The session tests fail then too.
- **Subagents take the same way,** each with the copy of its own allowed as before.
- **A Foreman has no guard,** so nothing is asked and nothing refused.

Known limits:

- The shell gets around it, as decision 47 says, and so does `eval`. omp also lends the shell some tools of its own as
  commands. One of them, `ast_edit`, rewrites files. It took a file outside and prepared the change, which a second
  command would have made. That one was not run.
- In the edit mode `magic`, omp names the files as in the others. What another model then makes of the words was not
  tried, since the tests have none.
- Writes to `ssh://` and `vault://` were not tried without the guard. By omp's code both can write.
- No model has read the words of the three new refusals.
