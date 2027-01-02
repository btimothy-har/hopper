---
status: active
areas: [crates/domain, crates/protocol, crates/server, crates/store]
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
- **The command is filed with the text,** and may be a whole script. So what runs is what the person saw.
- **What the person approves holds nothing that they cannot see.** An agent is refused what shows nothing, in every
  field, with its place. Unicode itself names these characters (`Default_Ignorable_Code_Point`), also for what it adds
  later, and a few that are drawn empty come to them, in `crates/domain/src/outbox/seen.rs`. Everything else may stand.
  A rule for what may stand was tried, and dropped: it took tables of emoji, marks and scripts, and each new Unicode
  would have had honest text refused.
- **Some of these stay possible where their neighbour shows that they are needed:** the joiners and colour selectors of
  emoji and of other scripts, the letters of three flags, and marks of direction. In the command none of them is taken,
  since a path with a joiner at its end looks like the plain one and names another. No blank is taken there but a space,
  a tab and the end of a line, as a shell knows no other.
- **Where nobody can put it right, nothing is refused.** What the person pastes loses such characters, since they never
  saw them, and so does what a command printed. A line of code shows U+FFFD instead, since a review may be about it.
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
- **How the command ends says what came of it:** 0 is sent, 75 is not known, and anything else has failed. 75 was
  added after a try on GitHub: `gh` ended with 1 and `unexpected EOF` for a review that was published, as the
  connection broke before the answer came. Only the command can find that out. A failing is no proof that nothing
  arrived, and the person can have the text sent again, so the agent is told not to send it in another way.
- **A Foreman changes or takes back a text in its own worksite only,** as it goes on with what its Operators filed. That
  Operator hears of it in the ticket, or it would go on with the old version. It need not answer that. In another
  worksite it can say in the ticket what should change.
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
- **Some unseen characters can stand where they change nothing,** such as a colour selector behind an arrow, or a mark
  of direction in a line with letters that are written from right to left. Hopper looks at the neighbour only. To know
  more, it would have to lay out the line.
- **A few honest texts are refused,** such as a Japanese name with a selector for the form of a character (U+E0100 and
  on), and Mongolian with its own selectors. Most of these selectors change nothing that anybody sees, and could spell a
  message. The name can be written without one.
- **An agent that finds a mistake in the five seconds can do nothing.** Only the person can stop a text then.
