---
status: superseded
superseded_by: 125
areas: [agents/omp]
---

## 123. The guard on omp judges the files that omp says a call changes

An Operator's guard keeps the engine's own file tools in its copy (decision 47). On omp it looked at the `path` of a
call, and let everything through that began like an address. With omp 19.8.11 that missed most ways to name a file. In
omp's default edit mode the path stands inside the edit's text, so an ordinary `edit` of any file outside went through.
So did `write` to `[<path>#ABCD]`, `@<path>` and `:<path>`, `edit` on `file://<path>`, an edit that moved a file out,
and `conflict://1` for a conflict in a file outside.

**What the guard is for:** it keeps omp's file tools from changing a file outside the copy by any spelling that a model
would write for a path, and by all that were found. It is not a wall. The shell is open beside it (decision 47), so an
agent that means to get out needs no trick spelling.

- **The adapter asks omp's own `WriteTool` and `EditTool` which files a call changes,** and judges each by its real
  path. omp hands both to an extension, and `touchedFiles` answers without writing anything. Hopper repeats
  omp's rules about paths in one place only, the marks around a path (below), since a copy would soon be out of date.
- **A link is followed as the system follows it,** also one to a file that is not there yet. For `notes.zip:a.txt` and
  `data.sqlite:table`, where omp writes inside of a file, that file is judged too. A path that goes back up over a part
  that it names, such as `dir/../a.txt`, is refused as one that names no file: when `dir` is a link, omp names another
  file than it writes.
- **A path is judged in every way that it can be read:** as omp names it, as it is written, without the marks around it,
  and as each file whose name differs only by spaces around it. omp's edits open the file in `[../a.txt]` after
  naming one that is called so, and a path with a space before `local://` is a file on disk to them. All readings have
  to be inside. Only marks that omp was seen to drop are taken off: spaces and control characters, `*`, and quotes or
  brackets around the whole path. A model writes quotes for a path with a space in it. `[id]/page.tsx` is not wrapped as
  a whole and can be edited.
  **The price:** `*/a.ts` in the copy is refused as `/a.ts`, since omp drops the `*` in the mode `hashline`. `./*/a.ts`
  works.
- **In the mode `hashline`, omp's own list of the paths in a call is judged too.** For a call with several files its
  class names `'../a.txt'` with the quotes on, and the edit takes them off. In the other modes that list also has every
  line of the new text that stands in brackets, so it is not used there. For `[id]/page.tsx` the class names no file and
  only this list does.
- **In `hashline`, a call with a `path` beside its text is refused whole.** The text names the file there, and omp makes
  no list of its own when the model wrote a `path`, so nothing says for certain which file changes. The words tell the
  agent to leave `path` out. **The price:** nothing, once it is left out. A file in the copy is then edited as before.
- **An answer from omp with an address still in it names no file.** For `file://..%2fa.txt` omp names
  `<copy>/file:/..%2fa.txt`, and then edits the file that the address says. The adapter does not decode it, which would
  be omp's rules over again. **The price:** a file in a folder of the copy that is called like a scheme with its colon,
  such as `file:`, cannot be written, and neither can a file whose own name ends so, such as `b.ts:`.
- **Doubt refuses.** Where omp's answer and what it does can differ and no simple sign tells, the call is refused and
  this file names the form. A rare spelling inside the copy may be refused. A file outside may not change.
- **An edit that is more than a text is asked about in two modes,** the one of the settings and `replace`. With a model
  of Cursor's, omp runs edits in `replace` whatever the settings say, and the call is not marked. Such an edit is never
  a text alone, and in a text that mode takes a line of the new text such as `["/usr/bin"]` for the file.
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
- **`ast_edit`, `tts` and the writing actions of `lsp` are refused.** omp's classes for them do not name the files.
  Which actions of `lsp` write is omp's own answer too, from its `LspTool`. If that cannot be asked, `lsp` is refused
  as a whole. **The price:** an Operator cannot rename a symbol across files or rewrite code by pattern, not even inside
  its own copy. It makes such a change with `edit`, file by file, which is slower. It cannot preview a rename or list
  `code_actions` either, since omp counts both as writing. Looking code up goes on. Bringing these back inside the
  copy, by judging the paths that such a call is given, is work of its own.
- **All of this holds before the server has answered too** (decision 122).
- **Subagents take the same way,** each with the copy of its own allowed as before.
- **A Foreman has no guard,** so nothing is asked and nothing refused.

omp's tools that can change a file, from the tool list of omp 19.8.15, which has the same names as that of 19.8.11:

| Tool | On without a setting | For an Operator |
| --- | --- | --- |
| `write`, `edit` | yes | judged by the file |
| `ast_edit` | yes | refused |
| `lsp`: all but the actions that omp calls reading | yes | refused |
| `tts`, which writes a sound file to a path | no | refused, only read from the code |
| `bash`, `eval`, `debug`, which run programs or code | yes | the shell's limit (decision 47) |
| `github`, `gitlab`, which check out a branch with git | no | not looked at, as in the shell. Only read from the code |
| `learn`, `manage_skill`, which write omp's own skills | no | not looked at, only read from the code |
| `generate_image`, which saves to the temporary folder | no | allowed there anyway, only read from the code |

While the shell is on, omp offers `ast_edit` and `lsp` as commands in it and not in the model's list of tools. It tells
the adapter of them by name all the same, and the refusal is what the command prints.

Known limits:

- The shell gets around the guard, as decision 47 says. So does code in `eval`, with its own `write()` too. A tool of
  omp's that is called from there is held as any other.
- **In the mode `hashline`, one form still changes a file outside:** a text about `[[../a.txt]#ABCD]`, with both a
  `path` and a list `paths` beside it that the model made up and that name a file in the copy. That looks like omp's own
  list. It takes a mode that is not the default, two arguments that omp does not ask for and a spelling that nobody
  writes for a path. What else is found in `hashline` with arguments of the model's own beside the text belongs here
  too.
- In `hashline`, a row of new text without its `+` that begins with `¶` and a path outside, such as `¶/etc/hosts`, is
  refused although the file is in the copy. With the `+`, as omp asks, it works.
- That omp opens no file by yet another reading of a path is not proven. With omp 19.8.11, about 90 spellings of a path
  outside were tried alone in all five edit modes, in `magic` and with `write`, and about 105 as the second file of a
  call in `sloppy`, `hashline` and `apply_patch`. Whoever checked the change tried about 10,800 calls with one file, and
  later more than 200,000 in six modes. All that got out in the last ones were in `hashline`, with a `path` beside the
  text. A spelling found later that nobody writes by accident is added here as a limit. One with a plain, quoted or
  bracketed path, or in the default mode, is a fault to repair.
- A second name of a file outside (a hard link) looks like a file of the copy.
- With a model of Cursor's, omp deletes files by a way of its own, which tells no adapter. That is only read from the
  code, as is its bridge for edits. No such model was tried, and the test holds omp's `edit` to `replace` instead.
- Looking code up with `lsp` was seen to get past the guard, without a language server: omp answered that there is none.
  No real answer of one was seen.
- In the edit mode `magic`, omp names the files as in the others. What another model then makes of the words was not
  tried, since the tests have none.
- Writes to `ssh://` and `vault://` were not tried without the guard. By omp's code both can write.
- No model has read the words of the four new refusals.
