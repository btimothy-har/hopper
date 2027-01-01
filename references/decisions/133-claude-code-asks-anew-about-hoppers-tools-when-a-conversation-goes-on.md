---
status: active
areas: [agents/claude-code]
---

## 133. Claude Code asks anew about Hopper's tools when a conversation goes on

Claude Code goes on with a conversation and lists the tools that the conversation had, until a tool is called. So after
an upgrade, a turn that a post started lacked the new version's tools. When the program starts with a conversation that
has begun, the adapter now treats every tool as it treats one that came late: it holds it back once, has Claude Code ask
again and answers that the prompt cache may be lost. On Claude Code 2.1.355 a line typed at the terminal had the new
tools without this, and omp 19.8.11 has them in either case.

After `/clear` and `/resume` it is as before: nothing is held back, unless tools came late, and a request there can now
and then still lack tools until the first tool call. Holding back after `/clear` too was tried: in a turn that began
right after it, a request could reach the model with none of Hopper's tools, `post` among them, which is worse than
lacking a new one. A Restart starts its turns right after the tools are registered too, so it was measured, on 18 cores
with a load of 31 to 42: in 20 runs with a post waiting, and 10 with a line typed up to half a second after the session
opened, no tool was missing from the first request or a later one.

What was weighed:

- **Only the answer that the cache may be lost,** without holding back. It was tried and changed nothing.
- **Holding back only the new tools.** The adapter does not know which ones a conversation had. To know it, Hopper
  would have to keep that for each conversation.
- **A known limit,** since the fault ends with the first tool call. The repair is too small to be worth living with it.

**The price:** it rests on how Claude Code asks about tools, which another version may change. The session tests for a
conversation that goes on show that. When no tool changed, the tool list and system prompt that reach the model are the
same as without the repair. When one did, the list changes with the first request, and the cached prompt is paid for
once more.
