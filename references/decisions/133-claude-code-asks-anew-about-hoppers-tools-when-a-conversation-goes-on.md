---
status: active
areas: [agents/claude-code]
---

## 133. Claude Code asks anew about Hopper's tools when a conversation goes on

Claude Code goes on with a conversation and lists the tools that the conversation had, until a tool is called. So after
an upgrade, a turn that a post started lacked the new version's tools. The adapter now treats every tool of a
conversation that has begun as it treats one that came late: it holds it back once, has Claude Code ask again and
answers that the prompt cache may be lost. It does so after `/clear` too, which makes a conversation with a file,
although a cleared one lists its tools anew by itself: each try to leave it out opened a race. A post in the first tenth
of a second after `/clear` can still be read with the old tools, and those after it are not. On Claude Code 2.1.355 a
line typed at the terminal had the new tools without this, and omp 19.8.11 has them in either case.

What was weighed:

- **Only the answer that the cache may be lost,** without holding back. It was tried and changed nothing.
- **Holding back only the new tools.** The adapter does not know which ones a conversation had. To know it, Hopper
  would have to keep that for each conversation.
- **A known limit,** since the fault ends with the first tool call. The repair is too small to be worth living with it.

**The price:** it rests on how Claude Code asks about tools, which another version may change. The session tests for a
conversation that goes on show that. When no tool changed, the tool list and system prompt that reach the model are the
same as without the repair. When one did, the list changes with the first request, and the cached prompt is paid for
once more.
