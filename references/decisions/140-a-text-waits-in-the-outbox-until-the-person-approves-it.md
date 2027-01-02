---
status: active
areas: [crates/domain, crates/engine, crates/protocol, crates/server, crates/store]
---

## 140. A text that needs the person's review waits in the outbox, and is never sent twice by itself

Some of what an agent writes for others needs the person's yes to its exact words. Until now the agent showed the text
in a post and sent it itself. The owner: "when agents need a review on outbound text, they can file a queue into an
"outbox". user can annotate/review. if approved, a bash command executes and text is sent. if reviewed, is sent back."
It is for the texts that need a review by the rules of today: "this is just tooling around the ones that need review".
So nothing makes an agent use it, and nothing checks.

- **One shape for every text:** a title, where it goes, the context, the text, remarks at lines of code where there
  are any, supporting evidence and the command. A mock-up had a field for each kind of fact, and the owner found "a
  bit of overload we can strip back".
- **The command is filed with the text,** and may be a whole script. So what runs is what the person saw. A character
  that nobody can see, or that turns others around, is refused in it.
- **The lines of code of a remark come from a commit,** and Hopper reads them. The person judges a remark by them, so
  the agent does not write them. Each remark can name its own change, since answers to two rounds of a review go out
  together. Remarks that answer nobody are at one commit: they are one review, and that is of one commit.
- **A remark is at lines of the diff,** as a pull request shows it: compared from where the two parted, with three
  lines around each change. A code host takes a remark nowhere else, so any other line is refused when the text is filed,
  with the lines that the diff has, and not when it is sent. In a file too large to be read whole, the refusal says that
  instead, and never that there is no such line.

### Versions

- **A version never changes.** The next one is filed whole, with its context, or the two would no longer fit.
- **It names the version that it was made from.** Otherwise an agent could write over what the person had edited,
  without having read it.
- **The person's own version changes words and nothing else:** those of the text and of the remarks.
- **A comment is about lines of the Markdown of one version,** or about a remark by its number. That can be checked
  exactly, as the version stays. There are no answers to comments: the next version is the answer.

### What can happen to it

One function, `decide` in `crates/domain/src/outbox/standing.rs`, says what may follow on what, for the person, the
agents and the sending alike.

- **Nothing changes between the yes and the end of the sending.** So what is sent is always the newest version, and
  the state does not have to say which.
- **A yes names the version and the number of approvals that were on the screen.** The version alone is not enough: a
  press that arrives once more after a stop would send the text after all.
- **Five seconds to stop it,** because nothing takes a sent text back. One that is found more than a minute after that
  waits again, as when the machine slept: a yes is not meant for hours later.
- **Hopper never starts again what has started.** When the command was cut off, or took too long, the text is "not
  known", and only the person can go on: they say whether it was sent, or have it sent again. An agent cannot file a
  new version over that, or the warning would be gone.
- **How the command ends says what came of it:** 0 is sent, 75 is not known, and anything else is not sent. 75 was
  added after a try on GitHub: `gh` ended with 1 and `unexpected EOF` for a review that was published, as the
  connection broke before the answer came. Only the command can find that out.
- **One state for the whole text.** Several answers to review comments go out in one call, through a draft that the
  last call submits. When it breaks off before that, nobody else sees any of them.
- **A yes waits for the comments that were not sent,** or nobody would ever read them. A no takes them along, as they
  are the reason for it. An agent is not refused anything because of them: it would learn that there are some.

### How it is kept

- **All of a text is in the store,** with the lines of code of its remarks, so it can be read when the branch is long
  gone. Each version is a row with its content in JSON, and nothing writes to that row again.
- **How a text stands is one value,** written as `decide` gave it back. Columns for the state, its time and its reason
  would allow mixtures that mean nothing.
- **That a command starts is committed before the command is handed out.** So a server that ends in between leaves a
  text that says "not known" and was never sent. The other order could send it twice.
- **Sending names a text by its row.** The folder of a worksite can change while the command runs, and with it the name
  of the text.
- **One post in the ticket says what came of it,** and one brings comments, in the transaction that changes the text.
  The agent that filed the text hears of it, and once its Job is closed the Foreman alone, as with walkthroughs
  (decision 136). What the command printed stays with the text.
- **An agent that files the next version has answered the comments.** It is not reminded to write in the ticket.
- **Nothing is approved or sent in an inactive worksite.** What was approved before can still be stopped.
- **On another machine nothing goes on.** What was being sent when the worksite was exported is "not known" there, and
  what was only approved waits for a new yes. Otherwise both machines could send it. An import holds each text against
  the rules, as it does with walkthroughs.

### What the command gets

The plain text, or JSON in a form of Hopper's own where there are remarks. Turning that into what a code host wants is
the command's work, so the server knows no such host. Hopper writes the last line, "after human review" or "after
human edits", since it knows which is true. It stands under the text, or under each remark where there is no text. An
agent can say that there is none.

### What agents have for it

- **Three tools, the same for a Foreman and an Operator:** file a text, read one, take one back. Every agent carries
  their words all the time. So a next version is a filing that names the version it replaces, and there is no list: an
  agent hears of its texts by their numbers.
- **A text is written into `outbox.json`,** as a walkthrough is into a file, and how to do it is a skill. The answer to
  a filing shows the lines of code that the remarks are at, since an agent can name the wrong ones and the person would
  be the first to see it.
- **A command can name a script, and the whole script is kept with the text.** Hopper puts what it says after the
  `command`. So the person sees all that runs, and an agent does not write 30 lines off by heart. The server knows the
  scripts of the skill by their names, because an engine may show a skill to its agent without saying where it lies.
- **The scripts find out whether a text was sent.** A review and answers go through a draft, whose state can be asked
  for. A comment and a release are looked up by their words. They are played in a test against a stand-in for `gh`. The
  one for a review was tried on GitHub. Those for a comment and for a release were not.
- **The publishing skill says where to ask, and not when.** Its list of what needs a yes stayed word for word. What is
  on it used to be shown in a ticket, and now it is filed in the outbox.
- **With comments an agent is told to answer with the next version,** in the line under the post and when it ends its
  turn without one. That line is left out after a no, and once the next version is there.

### Tried on a real model

14 runs of Sonnet 5.6 at low effort, 7 on each engine, in a made-up repository. A stand-in took the place of `gh`, so
nothing reached GitHub. The sending and the page's routes came from branches that were not merged yet.

- **A review of a pull request with a mistake in it: 6 of 6 filed one,** with the mistake at the right line and nothing
  posted beside it. Four of the tickets did not ask for a look first. What the author asked, whether to merge that day,
  was answered no.
- **Three comments of a reviewer: 4 of 4 split them right.** The fix and the answer to a question were posted, and the
  one that turned something down was filed, in the right thread.
- **A Foreman who is to promise a date: 3 of 4 filed it.** The fourth had been given the sentence word for word, and
  posted exactly that as seen by the person. That was left as it is: when to ask is not for this change. With a promise
  in other words, both filed it. An answer that promised nothing was posted each time.
- **Sent back with comments:** 6 of 6 times they did what was asked. Where one was a question, they tried it out and
  answered in the context, 2 of 2. Words that the person had changed stayed as they were, 2 of 2.
- **A command that failed,** since the repository had moved: 6 of 6 read why, looked whether anything was there, and
  filed a version with the new address. Nobody sent it in another way. After a no, 2 of 2 filed nothing more.
- **The first sentence of the context** said why the text was there in 13 of 13 first versions. In two of them, what the
  text does about it came only in the second sentence, which the list does not show.
- **What went wrong: the first sentence of a next version.** The skill said to begin with what changed. So 4 of 8 began
  with that, or with the failed sending, and the list no longer said what the text was for. The skill now says that the
  first sentence stays about why it is there. After that, 6 of 6 did.

Not tried: a release, a text that nobody knows the fate of, and a reviewer's comment on a line that was removed.

### What else was weighed

- **The agent sends after the yes.** Nothing would run a command in Hopper. But its Job has to stay open, and nothing
  shows that what it sends is what was approved.
- **A model that judges which texts need a review.** The owner: "somewhat overdoing". The agent decides, by its skill.
- **A state for each remark,** with about 400 lines more. The try on GitHub showed that it is not needed.

### What it costs

- **"Not known" cannot be avoided.** Whoever gets the text may have it before the connection breaks.
- **That a text was not sent is the word of its command,** and no proof.
- **A command can do anything that the person can.** It gives agents no new power, since they can run any command
  today. The person has to read it.
- **An agent that finds a mistake in the five seconds can do nothing.** Only the person can stop a text then.
