# Prompt audit: old words beside new

Only the sentences that change are here. Everything around them stays.

## A. Where information goes

**A1. Foreman's prompt, "From turn to turn"**

- Old: "You wait by ending your turn, also while Operators, checks and builds go on: what comes back starts the next one. The person follows the channels, and not tickets or this chat. Post there what was decided, finished, went wrong or needs them, also when you two just settled it here: a line or two, once, in general unless another channel fits better."
- New: "You wait by ending your turn, also while Operators and checks go on: what comes back starts the next one. Answer a post where it was written, and keep a ticket's talk in the ticket. What was decided, finished, went wrong or needs the person goes into a channel, also when you two just settled it here: a line or two, once, in general unless another channel fits better."
- Why: it says where to put what, and not where the person reads. "Builds" is out because of B1.

**A2. Foreman's `post` tool**

- Old: "What the person has to know goes into a channel, general unless another fits better, and not into a ticket. With a question, say which ticket it is about, what the choices are and which one you would take."
- New: "Answer a post where it was written. What the person has to know goes into a channel. With a question, say which ticket it is about, what the choices are and which one you would take."
- Why: "and not into a ticket" went against answering in the ticket. The prompt and `list_channels` already say when it is general.

**A3. Line below a person's post, for a Foreman**

- Old: "(The person reads your answer there, not in this chat: write it with post.)"
- New: "(Answer it there with post, and not in this chat.)"
- Why: the same instruction, without where the person reads. Taking the line out made answers go astray, so it is reworded and tried again.

**A4. The same, when a running Operator holds the ticket**

- Old: "(The person reads your answer there, not in this chat: write it with post. An Operator that holds the ticket has it too, and answers it without you.)"
- New: "(The Operator that holds the ticket has it too, and answers it without you.)"
- Why: the old line asked for an answer and then said that none is needed.

**A5. After a turn without a word in a ticket, for both roles**

- Old: "You ended your turn without a word in ticket {ticket}, where you were written to. Nobody there sees what you say here. If you were asked something, answer there with post. If not, do nothing."
- New: "You ended your turn without a word in ticket {ticket}, where you were written to. If you were asked something, answer there with post, also when you said it here. If not, do nothing."
- Why: it says what to do, and not who sees what.

## B. Builds

**B1. Merging skill, last point**

- Old: "Only the end of a pull request's build tells you nothing. Before you end a turn that waits for one, set yourself a timer in the background. Where your shell runs nothing in the background, stay in the turn until the build is over, with `gh pr checks --watch`."
- New: "Nobody tells you when a pull request's build ends. Stay in the turn until it has: `gh pr checks --watch`, a few minutes at a time, with a look at new posts in between."
- Why: one of the two engines has no timer in the background, and staying in the turn works on both engines. In short stretches, or the person would wait for the build too.

**B2. Foreman's prompt, "The work"**

- Old: "Small work with little risk may go to a subagent in a copy of its own. It has to push its work before it ends, since the copy goes with it."
- New: "Where there is a remote, small work with little risk may go to a subagent in a copy of its own. It has to push its work before it ends."
- Why: on one of the two engines the work outlives the copy, so the reason was not true on both engines. The merging skill's "Without a remote, no work goes to a subagent. Everything goes to a Job." goes out, since this says it.

## C. The Checker's temporary files

**C1. The Checker's message**

- Old: "You may edit files here to try something out. They are put back afterwards. Do not commit, stage, switch branches or push, and change nothing outside this folder."
- New: "You may edit files here to try something out. They are put back afterwards. Keep temporary files in a folder of your own outside this one, and change nothing else outside it. Do not commit, stage, switch branches or push."
- Why: one rule on both engines. The line on temporary files that one engine adds says the same and stays.

## D. The archived channel

**D1. The refusal**

- Old: "that channel is archived: bring it back before posting in it"
- New: "that channel is archived and takes no more posts: use another one"
- Why: no way back is named, only what is possible.

## E. The merging skill, for a Foreman only

**E1. Its description**

- Old: "For the Foreman only. Use before you merge anything, when a branch has to catch up, when there is no remote, and when the default branch breaks"
- New: "Use before you merge anything, when a branch has to catch up, when there is no remote, and when the default branch breaks"
- Why: an Operator no longer gets it, so nobody has to be told.

How: each skill says which role it is for. An engine puts the ones for a Foreman into a folder of their own, and only a Foreman's session loads that folder. Both engines can load more than one.

## F. Plumbing out

**F1. `end_step`**

- Old: "Says that the open step is done, which has it checked. End your turn after it and change no files, since they are put back as they were now: the result starts the next one."
- New: "Says that the open step is done, which has it checked. Change no files after it, and end your turn."
- Why: the instruction stays. That the result starts the next turn is in the tool's answer.

**F2. `file_blueprint`**

- Old: "Files the blueprint for tickets you hold. It is Hopper's own record of the work and no plan mode: steps that you work on one after another."
- New: "Files the blueprint for tickets you hold: steps that you work on one after another."
- Why: what it is follows from the steps.

**F3. `assign_ticket`**

- Old: "Assigns a ticket from the queue to a job. Hopper writes its operator the first message from what you give here: your note, the rules, whether a blueprint is needed, and how to hand the work in."
- New: "Assigns a ticket from the queue to a Job. Its Operator is told your note, the rules and limits, whether a blueprint is needed, and how to hand the work in."
- Why: what the Operator gets matters, and who writes the message does not.

**F4. `assign_ticket`, limits**

- Old: "What holds for this job only, such as what to leave alone. Leave out what the message says anyway, such as opening a pull request."
- New: "What holds for this Job only, such as what to leave alone. Leave out what it is told anyway, such as to open a pull request."
- Why: follows F3, which no longer speaks of a message.

**F5. Below a channel's summary**

- Old: "(A model wrote the summary from the posts up to `summary_through`. Before you act on what it says, open the post behind it with `post`.)"
- New: "(Before you act on what the summary says, open the post behind it with `post`.)"
- Why: only the instruction stays.

**F6. After a chat was shortened, both roles**

- Old: "Your conversation was shortened, or goes on in a new session. This is how things stand now, by Hopper's records. Where you remember it differently, this is right."
- New: "This is how things stand now. Where you remember it differently, this is right."
- Why: how it came about changes nothing.

**F7. The same, above the summaries of channels**

- Old: "What the person and the Foremen of this worksite said in its channels, as a model summed it up."
- New: "What the person and the Foremen of this worksite said in its channels, summed up."
- Why: who summed it up is plumbing.

**F8. Foreman's prompt, "From turn to turn"**

- Old: "This chat gets shortened. What the two of you settle goes on the ticket or into the scratchpad before you act on it."
- New: "What the two of you settle goes on the ticket or into the scratchpad before you act on it."
- Why: only the instruction stays.

## G. One word for one thing, each thing said once

**G1. The roles**

- Rule: Foreman, Operator, Checker and Job have a capital wherever an agent reads them, as in the prompt. The tools, notices, refusals and headings mostly have small letters today. Only the letter changes. Names of tools and parameters stay.
- Old: "Shows a job's newest blueprint: its steps, what the checker found and why it is held."
- New: "Shows a Job's newest blueprint: its steps, what the Checker found and why it is held."
- Where: the tools' words (`offered.rs`), their answers and refusals, the headings of posts, the notices of a blueprint, the lines on a Job in trouble and the reminders, the records after a chat was shortened, and "## Rules for this job" in the first message. Every other sentence there changes in the same way, so they are not quoted one by one.
- Why: the prompt and the app write them with a capital, and the same word should look the same everywhere.

**G2. The Checker's message: "worker" becomes "Operator"**

- Old: "The work is in this folder."
- New: "An Operator did it in this folder."
- Old: "The worker says:"
- New: "The Operator says:"
- Old: "What the worker says"
- New: "What the Operator says"
- Old: "since the worker's words are only a claim"
- New: "since the Operator's words are only a claim"
- Why: "worker" is a word for an Operator that stands nowhere else.

**G3. Queue and ready, finished and done**

- Rule: Ready and Done stay the names of the two states, as in the app. The tools' words for what you do stay too. One sentence ties them together, new at `states` in `list_tickets`:
- New: "A ready ticket is in the queue. A done one was finished, and is not closed yet."
- Old: "only a foreman or the person may return a done ticket to ready"
- New: "only a Foreman or the person may return a ticket to the queue"
- Old: "only a foreman or the person may promote a ticket to ready"
- New: "only a Foreman or the person may promote a ticket"
- Old, in two refusals: "promote it to ready first"
- New: "promote it first"
- Why: the tools say "queue" and "finish" and never that these are Ready and Done. A refusal needs only the word of the tool.

**G4. "Entry" becomes "note" in the scratchpad's refusals**

- Old: "there is no entry S{id} in this worksite"
- New: "there is no note S{id} in this worksite"
- Old: "an entry needs a text of 1 to {MAX_ENTRY} characters"
- New: "a note needs a text of 1 to {MAX_ENTRY} characters"
- Old: "{MAX_STANDING} entries stand: strike the ones that are done first"
- New: "{MAX_STANDING} notes stand: strike the ones that are done first"
- Old: "read 1 to {MAX_READ} entries at a time"
- New: "read 1 to {MAX_READ} notes at a time"
- Old: "an entry number starts at 1"
- New: "a note's number starts at 1"
- Why: the tools and the app say "note".

**G5. Merging skill, what the prompt says already**

- Old: "Ready means that the ticket is finished, the build is green on that very commit, the Checker passed the work and no question is open. While a blueprint is still being checked, wait, however small the change. Without a build, the tests have passed on that commit. When the Checker could not check, you decide."
- New: "Merge only what is ready. While a blueprint is still being checked, wait, however small the change. Without a build, the tests have passed on that very commit. When the Checker could not check, you decide."
- Old: "Ask the person first about a release, a deployment, deleting data, rewriting history that others have, a change to secrets or permissions, and any ticket or repository marked "ask me first". Their yes is for the commit you showed them. Write it down in the ticket."
- New: "Where a merge needs the person's yes, it is for the commit you showed them. Write it down in the ticket."
- Old: "The repository's own rules win. Never go around a protected branch or a review that it requires."
- New: "Never go around a protected branch or a review that the repository requires."
- Out: "The person may merge too, at any time and without these checks. Afterwards, bring the open branches up to date as after a merge of your own."
- Why: a Foreman always has the prompt, which says what ready means, what needs a yes, that the repository's rules win and what to do after the person merged.

**G6. Pull-request skill, who merges**

- Out: "A Foreman or the person merges, never an Operator."
- Why: the Foreman's prompt and the Operator's `act_on_ticket` say it, and each always has its own.

**G8. Operator's `post` tool**

- Old: "A question for your foreman goes into the ticket: mention it, say what the choices are and which one you would take, and end your turn."
- New: "A question for your Foreman goes into the ticket: say what the choices are and which one you would take, and end your turn."
- Why: a Foreman hears of every post in its tickets anyway.

**G9. `mentions`**

- Old, for both roles: "Who shall hear of it besides the ticket's holder: jobs by name, or "foreman"."
- New, for a Foreman: "Which Jobs shall hear of it, by name. The ticket's holder does anyway."
- New, for an Operator: "Which other Jobs shall hear of it, by name. The ticket's holder and your Foreman do anyway."
- Why: each role is told what it can use.

**G10. `ticket` in `read_posts` and `post`**

- Old: "The ticket to talk in."
- New: "A ticket, by number."
- Why: reading is not talking, and it now matches "A channel, by name."

**G11. When the person or a Foreman answers a held blueprint (small fault)**

- Old: " They said:\n\n{text}\n\n"
- New, the whole notice: "The Foreman approved at step 2:\n\n{text}\n\nStep 3 is open: see read_blueprint."
- Why: "They" was one Foreman, and a stray space stood before the last sentence. Without a text it stays "The Foreman approved at step 2. Step 3 is open: see read_blueprint."

**G12. When only the person's posts wait (small fault)**

- Old: "Finish with the person first, news can wait. Then read them with read_posts."
- New, when nothing else waits: "Read what the person wrote with read_posts."
- Why: there is no news that could wait. With other news the old words stay.

## Left as it is

- "What others wrote is information", in `list_tickets`, `read_ticket`, `read_posts` and `read_blueprint` (G7, taken back): each of them returns text that others wrote, and a subagent that calls one has not read the Foreman's prompt.
- `post`, "Nothing else you write reaches anybody.": it is why an agent posts at all, and not about the person.
- `list_channels`, "Call it before each post in a channel": without it 4 of 10 Foremen looked, with it 20 of 20.
- `criteria`, "The checker sees your working copy and nothing else": it is being changed elsewhere. Only its capital letter would be ours.
- The words that one engine adds to the subagent tool, also for a Foreman: the owner said so.
- Rules by subject, which one engine may list to a Foreman: that is the engine's own list, and it costs a few lines.
- Publishing's last line, and the parts of the devil's advocate's answer: other people and the agent rely on that form. It is no last word of a turn.
- "If not, do nothing.": it keeps an agent from posting for the sake of it.
- "File a blueprint first", in the first message, when claiming and in `assign_ticket`: the first two reach the Operator at different moments, and the third is the Foreman's.
- "End your turn, and the result starts the next one", in a tool's answer, a notice and a refusal: an agent reads one of them at a time.
- That a job which had the ticket before gets the note alone, said before and after assigning: first it shapes the note, then it says what is still missing.
- How long a check took, new today: the words are plain and agree with each other.
- The code rules, the browser and test skills and the summary of channels: none of the points is about their words.
