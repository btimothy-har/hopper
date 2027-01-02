---
status: active
areas: [crates/engine/prompts, agents]
---

## 94. A Foreman has a prompt of its own, in the place of the engine's

An engine's own prompt is for somebody who writes code, and a Foreman does not. By the owner's decision Hopper's text
replaces it, the same on every engine. Operators keep their engine's prompt.

- **omp** takes it as `--system-prompt-template`. A tail in omp's own folder brings back what omp's prompt lists: the
  skills, the repository's rules, the addresses that its tools open and the commands. omp adds a few lines at the end
  that nothing takes out, such as "each response must advance the task".
- **Claude Code** has it put in place by the adapter's hook, and keeps one line of its own that says what it is. With
  `--system-prompt-file` 2.1.355 never runs that hook, which also adds the standing rules, and they would be lost.
- **The server sends only what it alone knows:** the standing rules, and that a checkout has only some folders.
- **How to merge and how to publish are skills,** read when they are needed.

**On Claude Code a conversation that goes on keeps the old prompt until it is summed up,** also after an upgrade and a
Restart. Measured on 2.1.358 with a stand-in for the model: the adapter is asked for the prompt and answers with the new
one, and that answer is not sent. Claude Code sends the copy that it stored in the conversation. A summary replaces the
copy with the adapter's answer, and `/clear` begins with it. The standing rules travel the same way. omp sends the new
prompt from the first request after a Restart.

It is left so, since a conversation that goes on is summed up by itself, and who wants the new words at once can type
`/compact`. What was weighed:

- **The adapter sums the conversation up** when it starts with a changed prompt. It works. Not taken: it costs a summary
  of the whole conversation and loses detail at a moment that nobody chose. The adapter would also have to read Claude
  Code's stored copy to see a difference, and write the reminder itself, since its own hook for a summary does not run
  for one that it asked for.
- **The adapter writes the new prompt into the conversation,** as it does with late rules. Not taken: the model would
  hold two prompts that disagree, whether it follows the newer one was not tried with a real model, and it needs the
  same reading of the stored copy.
- **None of these changed what is sent after a Restart:** other ids for the sections, the scope `shared`,
  `breakPromptCache` on `prompt.section`, `--system-prompt-file` and `--append-system-prompt-file`.

**The price:** after the Restart Hopper no longer marks the Foreman as started before the upgrade, while it may go by
the old words for hours, or days when little happens, and with new tools (decision 133). **Come back to this** when an
upgrade changes a rule that has to hold at once: then the adapter summing the conversation up is the one to build.
