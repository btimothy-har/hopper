---
status: active
areas: [agents, crates/engine, crates/server, crates/domain/src/tickets]
supersedes: [122, 123]
amends: [47]
---

## 125. Nothing refuses or remarks on where an Operator changes a file

An Operator had a guard: the engine's own file tools were refused outside its working copy and the temporary folders.
The owner dropped it on 28 December 2026. Words keep an Operator in its copy now, as they keep a Foreman to its role
(decision 47). Its first message says that it changes files only in its copy and the temporary folder, and why.

In 55 recorded Job sessions on Claude Code, from 26 to 28 December 2026, the guard refused nothing. Operators made 39
calls of the file tools, all inside their copy or the scratch folder, and about 4,400 shell calls, which the guard never
covered. So it stood in front of about one call in a hundred. On omp most ways to name a file went past it until
decision 123, and no harm was met.

What was weighed:

- **Refusing.** To judge a call for certain, the adapter had to know how each engine reads a path. On omp that took a
  long list of spellings with known gaps left, and refused `ast_edit` and the writing actions of `lsp` even inside the
  copy, since omp does not name their files. An agent also had to wait for the server before its first write.
- **Telling:** the change happens, and the result of the call says that the file is outside. It covers only calls that
  name their file, so the calls that most need it would get none: a rewrite by pattern, a rename and the shell.
- **Nothing,** which was chosen.

What follows:

- **The server tells an adapter nothing about where an agent may write,** and no role is refused a file for its place.
- **An agent does not wait for the server before it writes.** After 30 to 40 seconds both engines take turns without
  the server's answer. The rules and tools that come late still reach the agent. omp has the rules from its next turn
  on. Claude Code keeps the system prompt that a conversation began with, so there the adapter writes them into the
  conversation.
- **One refusal stays, for another reason:** on Claude Code a subagent changes files only in a copy of its own, since
  two that change the same files at once would undo each other's work.

**The price:** a mistaken edit outside the copy happens, and nobody is told. It can change the person's own files or
another Job's copy, as a shell command always could.
