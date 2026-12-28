---
status: active
areas: [agents, crates/engine, crates/server, crates/domain/src/tickets]
supersedes: [122, 123]
amends: [47, 77]
---

## 125. Nothing refuses or remarks on where an agent changes a file

An Operator had a guard: the engine's own file tools were refused outside its working copy and the temporary folders.
The owner dropped it on 28 December 2026. Words keep an Operator in its copy now, as they keep a Foreman to its role
(decision 47). Its first message says that it changes files only in its copy and the temporary folder, and why.

In 55 recorded Job sessions on Claude Code, from 26 to 28 December 2026, the guard refused nothing. Operators made 39
calls of the file tools, all inside their copy or the scratch folder, and about 4,400 shell calls, which the guard never
covered. So it stood in front of about one call in a hundred. On omp most ways to name a file went past it until
decision 123, and no harm was met.

No subagent is refused a file for its place either, the owner's word the same day: the models go astray less than they
did, and are more capable. On Claude Code a subagent without a copy of its own had been refused the file tools, since
two that change the same files at once undo each other's work. In the recorded sessions of those three days that was
the only refusal of a file tool, and it was wrong: a Foreman's subagent that was told to write its result into the
scratch folder was refused, and its seven result files were lost. Words carry it now: what an agent on Claude Code reads
about starting a subagent says to give one that changes files of the repository a copy, and why.

The reason is told only there. The Foreman's prompt says to give a subagent a copy and not why, since it does not explain
how Hopper works inside, and omp's agents get no words of Hopper's about a subagent's copy beyond that.

What was weighed, for an Operator:

- **Refusing.** To judge a call for certain, the adapter had to know how each engine reads a path. On omp that took a
  long list of spellings with known gaps left, and refused `ast_edit` and the writing actions of `lsp` even inside the
  copy, since omp does not name their files. An agent also had to wait for the server before its first write.
- **Telling:** the change happens, and the result of the call says that the file is outside. It covers only calls that
  name their file, so the calls that most need it would get none: a rewrite by pattern, a rename and the shell.
- **Nothing,** which was chosen.

What follows:

- **The server tells an adapter nothing about where an agent may write,** and no agent or subagent is refused a file for
  its place.
- **An agent does not wait for the server before it writes.** After 30 to 40 seconds both engines take turns without
  the server's answer. The rules and tools that come late still reach the agent. omp has the rules from its next turn
  on. Claude Code keeps the system prompt that a conversation began with, so there the adapter writes them into the
  conversation.
- **A subagent without a copy works in its agent's folder,** on both engines. A subagent that asks for a copy still gets
  one, and what it leaves there is saved as before (decisions 73, 77).

**The price:** a mistaken edit outside the copy happens, and nobody is told. It can change the person's own files or
another Job's copy, as a shell command always could. Two subagents without copies that change the same files at once
undo each other's work. What a Foreman's subagent changes without a copy stays in the Foreman's checkout, as a stray
edit of the Foreman's would (decision 47), and is on no branch.
