---
status: active
areas: [crates/engine, crates/server, crates/domain]
---

## 138. Agents have four tools and a skill for walkthroughs, and decide themselves when to make one

The owner wanted "letting the user ask for it, but still allowing the agent to decide when", and walkthroughs as
something that the person, the Foreman and the Operators all look things up in.

- **Four tools, the same for a Foreman and an Operator:** make, find, read and comment. Every agent carries the words of
  each all the time, so an answer to a comment is a comment with a number, and the diff comes through reading.
  Comments reach an agent as a post, so the line under it names this tool and not `post`: answered in the ticket, the
  person saw nothing. On an Operator's walkthrough it leaves them to that Operator, also once the ticket is finished.
- **How to write one is a skill,** read when one is made. It is too long to carry always.
- **When to make one is in the words of the tool,** since an agent that has not thought of it reads no skill. The person
  asks for it, or the agent finds that it helps them. Nothing refuses to finish a ticket without one, and no check asks
  whether one should have been made: a walkthrough that is made to get through a gate is not worth reading.
- **Making one posts nothing.** The agent names it in its own words (decision 102), and the answer of the tool says so.
- **What does not fit is told and not refused,** by the rules that the page draws with: a letter without a place, a
  place that is not there, and one that stands there more than once, where the first counts.
- **Reading gives the contents when a stop is named.** A table can have thousands of rows, and most who read one want to
  know first what there is. Long answers come in pages, since an engine may cut one without saying so.
- **Whoever did the work makes it.** A Foreman has the tool for a plan of its own. It did not see the work of a Job, and
  has no diff of it, so its prompt sends it to the Operator. A closed Job cannot be opened again, and then a new one
  makes the walkthrough, for a ticket of its own.
- **The Foreman holds a merge back for a walkthrough that the person asked for,** and not for one that an agent made by
  itself. Its prompt says so, and no gate does.

**What else was weighed:** a tool for each thing that can be read, and one for answers. That is more to carry, and more
to choose from. Handing out the files of a walkthrough as paths would leave copies that somebody has to clear away.

**What it costs:** an agent that reads one gets no picture, only its caption and the name of its file.

**The tries:** 25 runs of a real model with these words, on both engines, in a made-up repository. A run is one task, or
one round of comments, given to one agent. 14 came first, half on each engine. The Foremen among them handed out
7 more, which were ordinary work and say nothing about walkthroughs. The last 4 were about a Foreman who is asked
for the work of its Operator.

| What was asked | Did it right |
| --- | --- |
| A change, and the person wants a walkthrough of it | 4 of 4, in four to five stops |
| Two comments on one: a question of fact, and a wish for the change | 2 of 2 |
| A spelling mistake, with no word of a walkthrough | 2 of 2 made none |
| A change that can be seen, with no word of a walkthrough | 0 of 2 made one, and neither spoke of it |
| A number that was measured for an older change | 2 of 2 took it out of that walkthrough, and named it |
| A Foreman's plan: two ways to choose from, nothing built | 2 of 2, without a diff |
| A Foreman is asked for a walkthrough of what its Operator did | 1 of 1 asked the Operator, who made it, and named it |
| The same, with the Job closed and no word about that in the prompt | 0 of 1: it made one itself |
| The same, with what the prompt says now | 1 of 1 filed a ticket and gave it to a new Job |

- **The output of a command, pictures and a link** to a running page were in each of the first four. The output and the
  pictures came from files that the program itself had written, before and after the change.
- **Each comment was answered at its place,** and the fact was right. The wish was built, and a new walkthrough made.
- **The worst page** spoke of an (A) that was not to be seen: its place was only in "Before", and the page opens on
  "Now". The skill says so now.
- **Three times on one engine** an agent called the tool together with the command that wrote its files. Twice there was
  no file yet, and once the old content was taken. The skill says to wait, and the refusal says what to do.
- **That nobody made one unasked** was left as it is. The person can ask at any time, and a push at the moment of
  finishing would bring pages that nobody wants.

Not tried: the walkthrough that such a new Job makes, since that Operator was kept from the model, and a page of the
agent's own.
