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

Claude Code makes a turn's list of tools as the turn starts, and waits for none of the adapter's calls to ask again. One
made at the turn's start can come too late, and that request lacks what was held back. So the adapter asks again at the
moment it holds a tool back. One run of `a_post_that_starts_a_turn_after_a_late_answer_is_read_with_the_tools` failed in
CI on 2 January 2027, probably for this. That is inferred: its log does not show the order of events.

After `/clear` and `/resume` nothing is held back, unless tools came late. There the adapter registers the tools again,
and when one of them changed, Claude Code 2.1.358 takes about a tenth of a second for it and lists none of Hopper's for
part of that. A conversation whose turn started in that moment went on with none, `post` among them. So no post is
handed over and no typed line goes out while tools are being registered: from the end of the old conversation on, and
after a late answer at a start. A prompt waits 2 seconds at most for the server's answer, and registering then has 2
seconds of its own. A resumed conversation still keeps the list that it had, until its first tool call.

**What stays:** when the server takes longer than 2 seconds to answer after `/clear`, a conversation can go on without a
new version's tools, or in a rare moment without any of Hopper's. Any tool call brings them all back, `Bash` too.

When a late answer at a start comes while a turn runs, requests of that turn and of its subagents can lack Hopper's
tools while they are registered. They are back with the next tool call after that. A line that was typed during that
turn waits in Claude Code's own queue, past the adapter, so the turn that it starts can lack them too. The turn after it
had them all in 3 of 3 runs with the registering slowed.

What was weighed:

- **Only the answer that the cache may be lost,** without holding back. It was tried and changed nothing.
- **Holding back only the new tools.** The adapter does not know which ones a conversation had. To know it, Hopper
  would have to keep that for each conversation.
- **Holding back after `/clear` and `/resume` too.** It gives a resumed conversation the new tools. But under load a
  request after `/clear` reached the model with none of Hopper's, which is worse than lacking a new one.
- **Registering only the tools that changed.** One changed tool still takes all of them off the list for that moment.
- **Having the results of tool calls and the start of subagents wait too.** It was built and taken out. A running turn
  gets the tools back by itself, so it held up the busiest path there is for nothing that lasts, and a queued line still
  went past it.
- **A known limit,** since the fault ends with the first tool call. The repair is too small to be worth living with it.

**The price:** it rests on how Claude Code asks about tools, which another version may change. The session tests for a
conversation that goes on show that. When no tool changed, the tool list and system prompt that reach the model are the
same as without the repair. When one did, the list changes with the first request, and the cached prompt is paid for
once more.
