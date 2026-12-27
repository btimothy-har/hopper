# Decisions

Short entries, newest last. An open one says what the code does meanwhile. A missing number is a decision that a later
one replaced.

## 1. Rules are pure functions

Every rule about tickets, the scratchpad and identities lives in `crates/domain` and takes everything it needs as
arguments, the time included. The store loads facts, asks the rule, and writes what it answers in the same transaction.
So a rule is tested without a server.

## 2. Callers name the action, not the state they expect

A request says `claim` or `release`. It never says "the ticket is claimed, and here is a note", because the ticket may
have moved since. Otherwise a note written on a ticket that was just released could claim it for whoever wrote it.

## 3. The queue is one list

A ready ticket's rank is its position in the whole queue, rewritten together. A released ticket that simply got its old
number back would share it with whichever ticket had it by then.

## 4. Undoing an assignment checks the assignment, nothing else

Each assignment has a serial. Undoing one works only while that serial still stands. The ticket's last change time would
not do, since moving any other ticket in the queue changes it too.

## 5. Notes are not ticket updates

Talking about a ticket is a post in its conversation and never touches the ticket. Only a named action does.

Posts and ticket changes share one timeline and one id sequence, so their order is never a guess. Channels are for the
person and the Foreman. An Operator talks in its worksite's tickets.

## 6. Who someone is travels as fields

Hopper sends `kind` and ids, and each screen decides how to show them. A holder packed into one text would have to be
taken apart again by every reader.

## 7. Tickets, labels and waits belong to a worksite

Ticket numbers count from 1 in each worksite, and a ticket can only wait for tickets in the same worksite. Labels are
its own too.

## 8. One binary

The server, the command line, the web app, the prompts and the engine adapters ship as one file. Database changes are
numbered migrations that run at start, and a binary refuses a database newer than itself.

## 9. A write can be sent twice

A client may give a post or a new ticket a key of its own. Sending the same key again answers with what was written the
first time, so a client that lost the answer, for example because the server was killed, can always send again.

## 10. The TypeScript shapes are written by hand and checked by examples

A generator would add a build step and types nobody wants to read. Instead a Rust test writes one example of each shape,
and every closed set of words, into a TypeScript file that names the type each must satisfy. The web app's type check
fails when a field, a form or a word differs on either side.

## 11. The live feed always says where it stands first

Every connection starts with `ready` or `resync`, each with a cursor. A client that waits for it before reading its data
cannot miss a change in between. A page may also send the cursor as `?after=`, because a script cannot set the header.

## 12. The person and a Foreman may correct a ticket's words

A ticket's title and text can be edited after filing. The change is announced like any other, and the old words are not
kept. An Operator may still change labels only.

## 13. The web app's addresses live after the `#`

The server answers `/` and nothing else for the app, and a sign-in that ends at `/` needs no special case. The views
decide what an address means, and the server never learns of it.

## 14. Markdown is taken apart by `marked` and put together by us

`marked` only splits a text into tokens. The app turns each into an element and shows anything it has no element for as
the text it is, so nothing an agent writes can become markup. Links open only for full web and mail addresses. A picture
becomes a link, because loading it would tell its server that somebody is reading.

## 15. A draft keeps the key it was sent with

The key from decision 9 is stored with the draft before it is sent, so sending again after a lost answer works even when
the page was reloaded in between. Changing the text makes it another post and drops the key.

## 16. The browser tests use the browser that is there

They run in any Chrome, Chromium, Edge or Brave and download none. `HOPPER_TEST_BROWSER` names another one.

## 17. A session is found by its own id, in the core, every time

The server never stores an address that Herdr's core gave out. Each terminal carries its owner and session id as labels,
and every call looks it up by them. An address that was reused after a restart can then never reach the wrong agent, and
a server that starts again finds its agents without a record of its own.

## 18. Every engine starts through a launcher

The launcher gives the engine a session without a controlling terminal, so a program that asks for a password on
`/dev/tty` fails at once instead of waiting for ever. It keeps only the environment that Hopper set, and it ends the
engine's leftover children when the engine ends.

## 19. One tab holds the live feed for all, and a new connection reads everything again

A browser allows about six connections to one server, so the tabs share one feed. The leading tab numbers what it passes
on, and a tab that finds a number missing reads everything on its screen again. So does every tab after each new
connection. The app therefore sends no cursor: reading again is right whatever was missed, and it costs a few requests.

## 20. A restore starts the change feed at the time of day

A client may hold a cursor from after the backup, and it must not look valid again. The newest cursor cannot always be
read, since a broken store is one reason to restore. So the sequence jumps to the time in milliseconds, which is past
any id there ever was. Everybody signs in again after a restore, or a sign-in that was ended would come back.

## 21. A new key locks everybody out

The person's key is in a file. When the server finds another key there, it ends every link and browser the old one
signed in. That is the whole answer to a lost phone: replace the file and restart. A browser otherwise stays signed in
for 90 days, and a link works for ten minutes.

## 22. What a Job is told with an assignment is a post

It goes into the ticket's conversation like everything else that is said. Undoing the assignment leaves it there.

## 23. An action whose answer got lost is not sent again by the app

Filing and posting carry a key, so they can be sent again. An action on a ticket cannot: the ticket may have moved. The
app reads the ticket again, says that nobody knows whether the action happened, and leaves the next step to the person.

## 24. The server listens on this machine alone

A proxy in front, such as `tailscale serve`, brings it to a phone and speaks HTTPS. So Hopper needs no certificate, and
nobody else on a café's network can even connect. `hosts` in `settings.json` names what it may be reached under. A
cookie set over HTTPS is marked `Secure`, going by the proxy's `X-Forwarded-Proto`. A client that lies about that header
only spoils its own cookie.

## 25. Where files are

The key and `settings.json` are in `~/.config/hopper`. The store, its backups, the logs, the lock and the address of the
running server are in `~/.local/state/hopper`. `XDG_CONFIG_HOME` and `XDG_STATE_HOME` move them, and `HOPPER_HOME` puts
everything in one folder for a throwaway run. A setting nobody knows stops the start, because a misspelt one would
otherwise be ignored without a word.

## 26. The request log holds no query, header or body

One line for each request has the time, method, path, status, duration and who asked. Secrets and people's words travel
in the other parts, so they cannot get in. A failure adds its reason, which no client is shown.

## 27. Backups are made at the start and looked at every hour

There is one for each UTC day, and seven are kept. An old one goes only after today's is written, so a full disk never
costs a good backup. `hopper restore` works on a stopped server and keeps the store it replaces.

## 28. An adapter asks, and is never called

A session fetches its posts with a request that the server keeps open. It needs no port, and a server that restarts is
just an answer that comes late. The server says nothing about how an engine delivers a post, and learns only that it
entered a turn.

## 29. A post is known by a mark in its text

The server mints the mark when it hands the post out, after its words were written. An adapter that finds the mark in a
turn knows that the post is in it, and one that finds it in an old conversation knows not to deliver it again. The
conversation is the record, so the adapter keeps none.

## 30. The adapter answers approvals, and the person's refusals stand

A person may have set omp to ask before a tool runs. Nobody is there to answer, so the adapter allows each call once.
Listing every tool in Hopper's own settings would miss the next one that omp adds. A tool the person forbade is refused
by omp before anything is asked.

## 31. A working copy gets its branch last

A copy is checked out on no branch, the repository's set-up command runs in it, and only then does the branch start. A
branch that nobody works on stays for 30 days (decision 73), so one made earlier would stay behind after every failed
set-up. The command runs in `/bin/sh` with the environment of the person's login shell, and has ten minutes.

## 32. Two agents cannot remind each other for ever

What Hopper tells an agent in its own words wakes that agent alone, and nobody hears of the answer unless the agent
posts it. The message about a post left without a word (decision 102) comes once for each post. For what other Operators
wrote, an agent gets it three times at most in one ticket, until the person or a Foreman writes there again. Otherwise
two Operators could be made to answer each other for ever. After the third a silence is not noticed any more. That is
the price of an end, and the Foreman hears of every post in its tickets.

A Foreman hears of everything in its tickets, as a count (decision 59). In the first run on a real model the Operator
merged, said so, and the Foreman waited for ever.

## 33. A mark that nobody knows is passed over

An adapter repeats what it reports until it is answered, whatever the refusal says. After a restore the store may not
know a mark it once gave out, and refusing it would keep that session busy for ever. So the report is accepted and does
nothing. The post, if the backup has it, is handed out again under a new mark.

## 34. A mention is an agent's id and never its name

`mentions` in a post names agents by id, and the text is only text. Two Jobs may have the same name, and guessing who
somebody is by one sends words to the wrong agent.

## 35. A tool call has the session and its own id as its key

An engine sends a call again when the answer got lost, and the agent must not file two tickets by it. What a call writes
is kept with a key made of the session and the call's id, and the same key again answers with what was done. Posts that
`read_posts` hands out are kept with the call too, so a lost answer loses none of them. An edit has no key: it sets
whole values, so the second one changes nothing.

## 36. The last words of a turn are kept in the session alone

A turn's report has them whole, and the server posts them nowhere (decision 102). So nothing cuts them, and a megabyte
of them is in no conversation. The engines' tests read them from the report.

## 37. The Foreman's prompt is one file for every engine

`crates/engine/prompts` has it, and every engine gets the same words (decision 94). It says what the server cannot
enforce. What it can, it refuses, with words that say what to do instead. An Operator has no such file (decision 93).

## 38. A worksite has one open Floor

A second Foreman would order the same queue, and nobody could say which of the two a post in the worksite is for. A
Floor closes only once its Jobs have, so that no Operator is left without one.

## 39. An agent is there before it runs

Opening a Job answers at once, and its agent is `starting`. A working copy can take ten minutes when a set-up command
installs packages, and a phone would have lost the connection by then. What goes wrong is said by the agent, which can
be restarted or closed, and not by a request that nobody waits for any more.

## 40. An agent that stops keeps its tickets until it is closed

An agent keeps its id, its working copy and its conversation when it runs again, so it goes on where it was. Until then
it shows as ended with open work. Closing it releases what it holds and takes back what is assigned to it.

## 42. An agent whose terminal was lost goes on by itself

After a restart of the machine nobody should have to start ten agents by hand, and none of them did anything wrong. An
agent whose own program ended or was killed stays ended until a person restarts it: it could end again at once, for
ever. Its Foreman can too (decision 95). Both go on with the same conversation. When the engine no longer has it, the
agent starts a new one, because what it was told is still in Hopper.

## 43. Set-up commands for working copies are in `settings.json`

`setup` maps a worksite to a command, such as `{"/work/shop": "pnpm install"}`. It runs in every new working copy. The
command runs on the person's machine with their environment. It is set in the file, or on the settings' Worksites tab by
a signed-in browser, by the owner's decision: a browser is signed in only with a link or a code made at the machine's
own terminal, and a signed-in browser can already have agents run commands there.

## 45. A Foreman hears of everything in the tickets of its worksite

The tickets are the forum, by the owner's decision, and nobody has to remember a mention. How it hears is decision 59.

## 46. Tool calls that start or end programs wait for each other

A session sends a call again when the answer got lost, also while the first one is still at work. Writes to the store
carry a key made of the call. Opening, reopening and closing a Job cannot be undone with a transaction, so the server
keeps their last 200 answers in memory, and a call that comes again waits for the first. After a restart of the server
the rules have to do: the name is taken, or the Job is closed.

## 47. A Foreman's prompt keeps it from changing files, and a guard keeps an Operator in its copy

Work belongs in a Job, where it is planned and checked. For a Foreman that is a rule of its role, and its prompt carries
it. Hopper refused the engine's own tools for changing files too, until the owner found that too intrusive on
27 December 2026: guards on a Foreman are kept to a minimum.

- **An Operator's guard stays.** The engine's own tools for changing files are refused outside its working copy and the
  temporary folders. That keeps a stray write out of the person's folder and the copies of other Jobs. A shell command
  gets around it, so it only catches mistakes.
- **A stray edit of a Foreman's costs little in a repository.** It lands in the Foreman's own checkout, which then stays
  behind the default branch until the edit has landed or is dropped. The Foreman is told so, and nothing is discarded
  (decision 70). By a full path it can also reach the person's folder or a Job's copy, as a shell command always could.
- **Outside git the Foreman's folder is the person's own,** so there a stray edit changes the person's files, and Hopper
  keeps no copy of what they were.

## 49. A Blueprint is one value, and every change makes a new one

The rules take a whole blueprint and answer with the next one. The store keeps it as one JSON document beside the
columns it searches by, as it keeps changes for the feed. Nothing reads or writes a part of a blueprint by itself, so
tables for steps, criteria and items would only add ways for them to disagree. The open step is the first that has not
ended, and is never written down.

## 50. Only a report ends a step as passed

A checker that fails, takes too long, says nothing about a criterion or a fix, or finds something without saying what
leaves no report, and the blueprint is held. Whoever lets a step go on without a pass is written on it as `approved`. A
Foreman may approve what an Operator declined and what three looks did not settle. By the owner's decision it may also
let a step pass that no checker could check. It has to say why, and the reason stays on the blueprint.

The same goes for files. When an Operator ends a step with other files than the checker saw, it is checked again. On a
real model one rewrote a parser that way, and the step had passed unseen.

What the last build step is checked against, the whole change, is settled when the blueprint is filed. Asked at the
check, git would find no change left in a branch that was merged by then. A Job's first blueprint counts from the commit
its branch started from, so work done before the blueprint is seen too. A later blueprint counts from the files that the
last finished one's checker saw, since a squash merge or an old base would bring the earlier work back in.

## 51. A blueprint is changed as a whole list

An Operator sends all steps after the open one, instead of an action each for adding, moving and dropping a step. Other
goals, or other criteria for the open step, hold the blueprint until somebody agrees. An item is answered as fixed or
declined. A duplicate is a fix that names the other item.

## 53. A checker gets no credential

A check is one question to the engine whose answer comes back to the server, so it needs none, and there is nothing that
an agent could use to post a verdict. It works in the Job's own copy, where the tests can run without another set-up.
The Operator is at rest meanwhile.

No guard holds a checker back. It may read outside the copy, since code only works in context, and it may change files
in it to show that something does not hold. When it is done, however it ended, the server puts the files back as they
were when the step was ended, and the verdict counts. A server that was killed in the middle does so before it checks
again. If they cannot be put back, the blueprint is held.

Git can do that for the files it would show, and for nothing else. Ignored files, commits and what is outside the copy
stay as the checker left them, so its message asks it to leave those alone. What an Operator changes during a check is
undone too, because nobody can tell whose change it was, and `end_step` says so.

## 54. A blueprint's tickets are finished after the blueprint

Otherwise an Operator could finish a ticket whose check is still open, or that failed it. Blocking and releasing stay
possible, since both say that the work is not done. Whether a ticket needs a blueprint is chosen when it is assigned
(decision 93).

## 55. The new version installs itself, and an install over an old one is the upgrade

Only the new version knows what the new store looks like, so it does the work and there is one command to get right. It
stops the server, copies the store's files, brings the store up to date, swaps the program in one step and waits until
the server answers. If anything fails on the way, the old program, its service and the copied files come back. They are
the very same bytes, so nobody has to sign in again. A restored daily backup ends every sign-in, since it may be old.

## 56. Uninstalling asks the terminals about agents, not the server

A server that is stopped or broken is a common reason to uninstall. Working copies stay, because they can hold work that
nobody committed.

## 57. The server starts Herdr's core when none runs, and never stops or restarts one

After a reboot nothing else starts the core, and the agents would wait for somebody to notice. A person's own terminals
live in the same core, so Hopper only ever runs `herdr-core server start`, which leaves a running core alone. Two of
those at once end with one core. The core starts with the environment of the person's login shell, since their later
terminals build on it. It gets a service of its own from the system, so stopping Hopper does not end it.

- It is started for an agent that starts, restarts or should be running. A server without such agents leaves a stopped
  core alone. With one, a core that a person stops is back within seconds: stop the agents first to keep it stopped.
- A core that is away for less than three seconds is being restarted by somebody, and is left to them.
- A core that runs and does not answer is not touched. That and a failed start show as the agent's state, with the
  reason, under Agents. The server goes on trying, and agents that were running go on by themselves once there is
  a core. One that was only being started has ended, and says why. It takes a click on Restart.

## 58. Work in a repository inside a working copy is committed there

Git records a repository inside another one, such as a submodule, only as the commit it is at. So neither a saved patch
nor a check has its uncommitted files, and removing the copy deletes its commits as well.

- An Operator cannot file a blueprint or end a step while such a repository has uncommitted files. The refusal names it.
- A copy stays when closing it would lose such files, or commits that were not pushed. The Job's page says why.
- What the outer repository ignores is left out of both, as ignored files always were.

## 59. A Foreman is told how many updates wait, and reads them when that suits it

The person is talking to it. Five Operators that post would each cut in, and fill its context with text it may not need
yet. So it gets one line such as "6 updates: 2 tickets filed, 1 finished, 3 new messages", at most every ten seconds,
and reads five at a time with `read_posts`.

- The types are what the server recorded about each entry. Nothing is read out of a text.
- What the person says to it goes straight in: its direct line and a mention in a ticket. A channel is for what can wait
  (decision 67). An Operator gets every post whole, since it has one piece of work and a post is about that.
- The line is a delivery with a mark of its own, so an engine needs nothing new. That it was seen says nothing about the
  updates. They count as taken when they are read, also where they stand, in their ticket.
- Without anything new there is no second line. The next session of a Foreman hears of what the last one left.
- A post in a finished ticket still reaches the Operator that finished it, until the ticket or its Job is closed.
- It tells the person only when something was decided, finishes, goes wrong or needs them, and does so in a channel
  (decision 101). A turn over any other news ends with whatever the model says in its own chat (decision 102).

## 60. What a person types at a terminal stays there

Copying it would fill the conversations with half sentences.

- What the agent posts in a turn answers what it had read there, so a post that joined a typed turn is answered as well.
- Escape starts nothing. A post that waited then is read in the next turn, whoever starts it.

## 61. A Foreman hears of an Operator that does not go on

The person need not have the web app open. So Hopper tells the Foreman, in its direct line and counted like every other
update, when an Operator of its own

- does not run any more, with the reason,
- had a turn fail, or waits for an answer at its terminal,
- sits idle with a claimed ticket. A blocked ticket has said why, and one that waits for a check or its held blueprint
  goes on by itself. One that asked something and ended its turn is told of too (decision 86).

All but the first have to last for 30 seconds, since the next post or somebody at the terminal often ends them. Each is
told once, until the Operator works again. The Foreman can look at the terminal with `read_screen`.

## 62. `hopper open` is the one way in, and what it shows is a view

One command, without a folder, by the owner's word: `hopper open` opens the Foreman of the current folder and starts
whatever is missing before. The command that signs a browser in is `hopper web` for that.

- **Which folder.** The repository around the current one: its main checkout, also from a Job's copy. When a folder
  inside it is a worksite already, the nearest one counts. Outside git it is the folder itself.
- **In a workspace of Herdr's app** the Foreman gets a tab, the first one, with its Operators listed below it by their
  Jobs' names and with their state. Jobs come and go there by themselves. Asked again, the same tab is shown, in
  whichever workspace it is.
- **The tab is a view,** a terminal of its own that is attached to the agent's, and so is each Operator below it. Tried
  in a scratch Herdr: closing a tab ends its terminal, and which terminal another one belongs below is set once, at its
  start. With the agents themselves there, a closed tab would end the Foreman, and after each restart of the Foreman its
  Operators would be gone from the list. Views cost one small program for each agent.
- **An agent that ended** stays in the list, as one that needs the person, and Enter in its view starts it. `hopper
  open` starts the Foreman and no Operator.
- **In any other terminal** it attaches to the Foreman, and `hopper open JOB` to an Operator. A restart moves the person
  to the new terminal. An agent that ends while they are there is not started again, since they may have ended it.
  Until the new one is there, their own terminal keeps every key as it was pressed. In its usual mode it would turn Enter
  into a line feed, which engines take for a new line, and what was typed would wait in the agent's input.
- The server says which terminal an agent is in, and in which core. The core that the person's own terminal belongs to
  may be another one.
- It never installs anything. It starts a server that is installed, and otherwise says which command installs it.

## 63. What a rule can say where it is needed stays out of the prompts

The Foreman's prompt is about 5 KB, and an Operator has none. Hopper says a rule at the moment it is for: with the
number of updates that wait, with the news that a ticket is finished or an Operator ended, and as a refusal. `close_job`
refuses once when the Job holds a ticket, has an open blueprint or files that are not committed, and does it at the
second call. The standing rules in the scratchpad follow the Foreman's rules at every turn.

Most text that an agent publishes in the person's name needs no yes to its words, by the owner's decision. Its last line
says whether the person has seen it. The skill `publishing` has the wording and when to ask, and nothing else repeats
it.

## 64. After a compaction the server says where an agent stands

A summary is written by a model, and forgets. So the server fills a template from its own records, and no model has a
part in it. A Foreman gets the standing rules, held blueprints, its Jobs, the open tickets, the number of unread updates
and the newest notes. An Operator gets its tickets and its blueprint.

It is at most 6000 characters, about 1500 tokens. Each part may fill its share, and what it leaves goes to those after
it. A part names the tool that shows all of it and says how many it left out. A session that goes on from an earlier one
gets the same, as does the first Foreman after another one in the same worksite.

The omp adapter sends it from `session_compact`, straight after the summary. Handling `session_before_compact` would let
it into the summary itself, but omp 19.8.11 then stops compacting in the background, and the agent has to wait.

In the middle of a turn omp waits for no extension, and would hand the words over one step late or start a turn for
them. So the adapter adds them to what the model reads instead, at one place, until the next compaction.

## 66. The terminal is the direct line to an agent

The owner said so. With `general` as the catch-all, a second place to talk to the Foreman would do the same job twice,
and an Operator is talked to in its ticket.

- The server keeps the direct lines. It tells agents there how a blueprint goes on, and which Operators stopped.
- The app does not list them or count what is unread in them. An address of one opens the agent's session.

## 67. A post in a channel waits its turn, and stays open until it is answered

The owner said that only the person makes channels, and that a post in one never cuts into the Foreman's turn. Who wants
to interrupt has Stop, or the terminal.

- Every post of the person in a channel reaches the Foreman of the worksite, named or not. It joins the line that counts
  updates.
- What the person wrote is a kind of its own, in tickets too, and comes first: "2 from the person, 4 updates: ...".
  `read_posts` hands it out first as well, and says that the person reads the answer there. On a real model the Foreman
  otherwise answered in its own chat, where nobody who wrote in a channel looks.
- What an agent writes in a conversation answers the updates it has read there. The end of a turn cannot, since one line
  started it for all of them. `unanswered` on a conversation counts the person's posts that nobody answered.
- A new Foreman gets the channel posts of the person that no Foreman there has read, and so does the open one when an
  archived channel comes back. What was typed at a Foreman's terminal is not among them: it was for that one alone.
- The same holds for what the person writes in a ticket while no Foreman is there. What they did to a ticket is on the
  board, so it is not told again.

## 68. A Foreman's subagents may change files, each in a copy of its own

The owner said so: they can change and mutate files, but do not necessarily bring them back. By its prompt the Foreman
itself still changes none (decision 47).

- omp gets fixed settings for each role. `session.yml` holds for everybody, and `foreman.yml` is read after it. Both win
  over the person's own settings.
- What a Foreman's subagent changes stays in its copy. An Operator's comes back into the Operator's.
- omp gives a subagent a copy only when it is asked to. One without a copy works in the Foreman's folder, and what it
  writes stays there, as a stray edit of the Foreman's would (decision 47).
- omp loads the adapter afresh for a subagent in a copy, so what the main session was told is shared through the
  process. Otherwise the guard does not hold there, and Hopper's tools are missing.
- omp's copy of a worktree is a repository without a remote. The adapter includes the real repository's settings in it,
  so that a subagent can push what is worth keeping.

## 69. A Foreman has a checkout of its own

The person's folder has whatever branch and unfinished work they left there, and nobody may change it. So a Foreman
works in a worktree of the default branch, or in the folder in it that matches its worksite.

- It is on no branch, and is named after its Floor. So a restart finds it again without the store keeping its path.
- Closing the Floor removes it like a Job's copy: what was not committed is saved as a patch, and commits that nothing
  else holds get a branch.
- The remote is `origin`, or else the only one there is, whatever its name, also when that one is there for something
  else, such as a deployment. Several without an `origin` count as none, since nobody can say which it is. An only
  remote with another name was ignored before, and work started from the local default branch, which may be older
  without a word. Now all that holds for an `origin` holds for it, the refusals too: a Job while it is empty, and a Job
  and a Foreman while it names a default branch that it does not have, or while it is away and nothing below gives a
  start. Each refusal says what helps.
- Without a remote it starts from local `main` or `master`, or else from the branch that the person has checked out.
  When they check out another, new Jobs start from that one. A Foreman's checkout moves to it only if it has all commits
  of the checkout, and otherwise stays where it is, also at its next start, as decision 70 says of commits that are not
  on the default branch. A Job's branch never counts, so that looking at its work changes nothing. Where several remotes
  count as none, neither does the branch that is checked out. The clean-up of branches never goes by it: it would take
  the real default branch for an old one.
- It starts where a Job's copy does: from the remote's default branch, fetched then. A remote that gives no answer is
  asked three times, after pauses of 2 and 5 seconds, and once more if it answers right after that. No try begins once
  15 seconds have passed.
- When the remote stays away, both start from the default branch as it was fetched last, only where git has a record of
  which one that is (`refs/remotes/origin/HEAD`), or from the local default branch, only where the repository has no ref
  of the remote at all. Everything else is refused with git's reason, a Job and a Foreman alike, except a Foreman
  before the first commit, as said below. Refused is also a repository that was pushed from and has no such record yet,
  whatever the remote's name: a push leaves a ref and no record, and nothing is guessed from it. Refusing a Job always,
  as was done at first, since its work would be behind from the start, stopped work whenever the remote was away for
  seconds.
- Whoever starts that way is told once, in its own line, that it may be behind, why, and how it catches up. A slow
  remote together with a fault here, such as a leftover lock of git's, counts as a remote that is away, and git's reason
  is in what they are told.
- A remote that answers and is empty still refuses a Job: the first branch pushed there may become the default, and that
  would be the Job's own. A Foreman starts, since it can help the person to push.
- A start that reaches the remote writes that record where there is none, so that a repository made here has it like a
  clone. Like a clone, it then stays with that branch when the remote makes another one its default and keeps the old
  one: new starts, the refresh of a Foreman's checkout, the look whether work has landed and the clean-up of branches
  all go by the old one, until somebody runs `git fetch origin && git remote set-head origin -a`. Without the fetch git
  refuses, since Hopper fetches the old branch only. Hopper never changes a record that is there: pull requests and
  open Jobs still aim at the old branch.
- A start that reached the remote notices such a change. After the fetch it asks which branch is the default, for 10
  seconds at most, and goes on without an answer. The refresh and the clean-up do not ask. The answer is compared with
  the branch that the start uses, and not with the record: where the recorded branch is gone from the remote, a start
  goes on from the new default already, and there is nothing to tell.
- The Foreman is told of it, also when a Job's start found it, and tells the person. The Operator is not. A Foreman is
  told once for each change from one branch to another, which the key of the message holds, so a restart does not repeat
  it, and a new Foreman hears it once too. One gap is accepted: when the default goes back and then moves to the same
  branch again, and nobody changed the record, the second time is not told.
- In a clone that holds one branch, as `--single-branch` and `--depth 1` make it, the command that the Foreman passes on
  fails, since the fetch does not bring the new branch, and the record stays. There `git remote set-branches origin '*'`
  comes first. From then on such a clone fetches every branch, so the message does not advise it.
- The repository's set-up command does not run in it. A Foreman reads, and does not build.
- Outside git it works in the worksite itself. So it does before the first commit, when there is nothing to check out,
  where there is no remote, or the remote is empty or gives no answer. A Foreman has a checkout from its next start
  after that commit. A Job is refused, and told which command makes a commit, or git's reason where the remote gives no
  answer. Giving each Job a branch without a commit would not do: git refuses to merge the second one, whose history has
  nothing in common with the first.
- omp goes back to the folder that a conversation began in, whatever folder it is started in. A conversation from
  another folder is therefore forked into the agent's own.

## 70. The server keeps a Foreman's checkout current between turns

Leaving it to the Foreman would not do: a reset discards what is there, and a model has to remember it.

- The server fetches after each turn and every five minutes, and moves the checkout to the default branch. It does so
  only while the agent is at rest, and omp is not while a subagent runs. The one gap: omp says that it rests when a
  person interrupts its wait for a subagent.
- A checkout with files that are not committed, or with commits that are not on the default branch, stays as it is. The
  Foreman is told so once, among its other updates, until it is current again.
- Nothing is ever discarded, not even a file that git ignores.
- A remote that cannot be reached is asked once and again the next time, and nobody is told. Whoever starts then is told
  (decision 69).
- Nothing else that reaches for the remote ends an agent while it is away. The branch of a Job that closes stays, since
  nobody can say whether it has landed. The clean-up of old branches goes by the default branch as it was fetched last,
  or leaves a branch for the next time where there is no record of it. Pushing and opening a pull request are commands
  of the agent's own: they fail in its terminal, and it goes on.

## 71. The Foreman or the person merges, and the Foreman needs no yes

By the owner's decision, so that work goes on while they are away. An exception for Operators where there is no remote
did not hold: on a cheap model they merged everywhere.

- **The Foreman or the person merges, never an Operator.** Without a remote the Foreman merges with git. Where the
  person has the default branch checked out with files that are not committed, it waits and tells them.
- **The person may merge at any time,** without the checks below. The Foreman carries on from there.
- **Ready** means that the ticket is finished, the build is green on that very commit, the Checker passed it and no
  question is open. What the Checker could not check is the Foreman's to decide, and a trivial change needs only its own
  look.
- **One at a time,** what others build on first. The next branch then catches up and its tests run again. A conflict
  goes to its Operator, which updates its own branch.
- **When the default branch breaks,** it stops, takes that change back with `git revert` and tells the person.
- **A yes is still needed** for a release, a deployment, what cannot be undone, a change to secrets or permissions, and
  a ticket or repository marked "ask me first". A repository where a merge deploys counts as a deployment.
- **The repository's own rules win.** It never goes around a protected branch or a required review.

These are words in the Foreman's prompt and in the skill `merging`, and nothing in the server enforces them. An agent
has a shell, so only the remote can refuse a merge for certain.

## 72. A finding says whether the Checker saw the fault

Something that must be fixed was plain text, so an Operator could not tell a test that fails from a guess. It now
carries what is wrong, how to see it, and whether the Checker reproduced it or only read the code. The Checker is asked
to run it where that is possible.

- **It is no gate.** A fault that was only read must be fixed too, since some cannot be run.
- **Only the Checker says which it is,** and nothing verifies it. The form of its answer says what the word means.
- **A criterion that fails has no such mark.** The Checker says how it knows (decision 96).

## 73. What agents leave in a repository goes 30 days after somebody last used it

Jobs and agents leave branches and worktrees behind, and nobody clears them away. An agent that does could step on work
that is still going on, so the server does it by a plain time limit, whether the work landed or not. It looks every
hour. `leftover_days` in `settings.json` changes the 30 days, and 0 keeps everything.

- **Only what Hopper or one of its agents made.** git's own hooks (`reference-transaction` and `post-checkout`) record
  that, with the Job, the session and the time. They are set in the environment of a session and nowhere else, so
  nothing is written to the person's repository or settings, and what the person does is not recorded. They run beside
  the repository's own hooks, which `core.hooksPath` would have switched off. They only write down, and never stop a git
  command. A branch of the person's that an agent only commits to stays the person's.
- **They need git 2.54.** With an older git only what the server makes itself is recorded, which is each Job's copy and
  branch. The rest stays.
- **Hooks miss some of it,** so git and the files are asked again before anything goes. The newest commit and the
  branch's own log count as use, and so does any changed file in a worktree. A renamed branch is found again in git's
  log. A worktree that was moved, or made again by somebody else, is left alone.
- **Never** a branch that is checked out, the default branch, a locked worktree, one with another worktree inside, one
  whose last session still runs, or anything of an open Job.
- **Nothing is lost at once.** What was not committed in a worktree is saved as a patch. A deleted branch's last commit
  stays under `refs/hopper/deleted/` for another 30 days: `git branch NAME REF` brings it back.
- **A Job that closes takes its branch along when the work has landed.** Proof comes from comparing the content, since
  git does not list a squashed branch as merged: the default branch has its commits, or the same changes commit by
  commit, or all of it as one commit. Work that was edited while it was squashed, or reverted, counts as not landed.
- **Only local branches.** Those on the remote follow the repository's own settings.

## 74. A server can hold several engines, and an agent stays with the one it began on

The owner chose a setting per role with an override per worksite. The Checker is set the same way as the other two.

- **`engines` and `worksite_engines` in the settings name them.** What nobody set is done by the first engine, so
  nothing changes for a person who sets nothing. A change counts from the next agent or check on (decision 78).
- **Each session records its engine.** An agent with a conversation goes on with the engine that has it, since no other
  can read it. A changed setting counts for agents that have not begun one. The transcript is read by that engine too.
- **Sessions from before this get the first engine's name** when the new server starts, once, and keep it.
- **An engine is asked whether it can work before each session and each check,** not once per server. So signing in or
  installing it helps without a restart, and one that is gone stops only what needs it.
- **A name that this Hopper does not have is a fault of the agent that needs it,** not of the whole server, which would
  otherwise not start over one worksite's setting. The message lists the names there are.

## 75. How an agent is comes from Herdr, and a Job is open until it is closed

The owner said so. Ending a start because its engine has not called for a while would be a guess from the time that has
passed, and its program may still run.

- **No clock ends an agent or calls it failed.** One whose engine has not called yet is `starting`, and shows since
  when, until it calls or its program ends.
- **Only closing gives back what a Job holds** (decision 40). One whose program ended is still open.
- **The line that counts a Foreman's updates also counts its Jobs:** "4 updates: 1 finished, 3 new messages. Jobs: 2
  working, 1 idle, 1 blocked, 1 stopped". One whose program ended counts as stopped there, and as ended in the lists. It
  has no names: `list_jobs` says who, and `read_screen` shows one.
- The words are Herdr's: working, idle, blocked and error. Its done counts as idle, since both mean that a turn is over.
  Hopper adds starting and ended. When Herdr cannot be reached, a Job "cannot be seen". `list_jobs` and what an agent
  hears after a compaction use the same words.
- A change of status alone sends no line. What decision 61 tells is told as before.

## 76. A worksite can say where its checkouts go, and which folders are in them

`copies` in `settings.json` has both, for a worksite's Jobs and its Foremen:

```json
{"copies": {"/work/shop": {"folder": "/big/copies", "only": ["libs/shared"]}}}
```

Two settings need no script of the person's, and the server keeps its promise that nothing is lost, because it still
makes and removes every checkout.

- **`folder` holds the checkouts of that worksite.** Saved patches stay with Hopper's own files, so changing the setting
  loses none. A Foreman's checkout that was made before stays where it is.
- **`only` adds to the worksite's own folder.** A checkout has both, and the files directly in the folders above them,
  as git's sparse checkout does it. Without `only` it has everything, also when the worksite is a folder in a
  repository.
- **git writes `extensions.worktreeConfig` into the repository for this,** the only thing here that touches the person's
  own configuration. It happens only for a worksite that sets `only`. Their own checkout keeps all its files.
- **The agent is told** that folders may be missing and how to bring one in, or it would take them for deleted. A
  Foreman reads it in its rules, and an Operator in the answer when it claims a ticket.
- What an agent writes outside those folders is saved and put back like everything else.

## 77. How Claude Code runs as an engine

By the owner's decision it is an isolated adapter, with settings per role. Its session starts with no permission
prompts, no plan mode and no questions, and without the person's MCP servers. What the person's settings deny stays
denied, and what they want to be asked about is refused, since nobody is there to ask. What each role's model is,
decision 82 says.

- **It runs on the person's plan.** The recipe empties `ANTHROPIC_API_KEY`, which would be billed for every request.
  Before each session it asks `claude auth status`, so somebody who is signed out is told that and not a failed turn.
- **After Escape it takes no post until somebody has typed.** Claude Code does that itself, and the adapter does not get
  around it. A post that comes meanwhile stays waiting in the server and goes in with what the person types. The server
  stops a turn with Escape too, so its Stop has the same effect until an adapter can be told to stop.
- **Something counts as said when it is on disk.** Claude Code writes its conversation a moment late. The adapter waits
  for that before it reports a post as taken or a turn as ended, or a crash could lose what the server counts on.
- **A subagent changes files only in a copy of its own,** a git worktree from its agent's last commit. The adapter
  refuses it otherwise, a Foreman's too, since two that change the same files would undo each other's work.
- **The adapter makes that copy, in the agent's folder.** Every agent of Hopper works in a git worktree. From there
  Claude Code would make the copy in the person's own folder, and then refuse to write in it.
- **What a subagent commits is recorded, and what the adapter commits for it is not** (decision 73). Claude Code lets no
  git hook run for a plugin, and the adapter does not get around that. So the agent is told to have a subagent commit. A
  branch that has only what the adapter saved stays until somebody deletes it.
- **Its terminal title stays on.** Without it Claude Code does not tell Herdr either whether it works or waits.
- **Nothing is put back by itself.** Claude Code tells the agent where the copy is and names its branch, and does not
  say that somebody has to merge it. The adapter adds that line to the subagent's report. It first commits what the
  subagent left, on that branch, and takes the copy away: it lies inside the agent's folder, where it would pass for a
  change and keep a Job from closing. It does the same when the turn was stopped. The branch goes like any other
  (decision 73).
- **Subagents and commands may go on beside the turn.** They were off until 27 December 2026, since a turn would end
  without a subagent's work. But a late result starts a turn by itself, and a Foreman could not watch a build without
  staying in its turn. With them on, Claude Code runs every subagent that way. What holds for them:
  - **The agent counts as working until the last one has ended.** Herdr's core says so by itself.
  - **A subagent's copy stays until that subagent has reported,** and no longer goes with the agent's turn.
  - **A turn that is stopped ends them all,** and so does the end of the session. A Stop between turns ends none: the
    adapter does not hear of it. Until it does, a restart of the agent ends them.
  - **`end_step` is refused while one runs.** The check would undo what it writes in the working copy, and nobody would
    be told. The adapter refuses it, since the server does not know what an engine has running.
  - **A command is ended after an hour,** and the agent is told. A reminder and the update of a Foreman's folder wait
    until it is at rest, and so does the word that an Operator is idle. Behind a command that never ends they would
    wait for good.
  - **A check has none.** It answers once, so a late result would have nowhere to go.
- **A Claude Code that is killed leaves its commands running,** also one that the turn waited for. Closing an agent or
  starting it again leaves none.

omp could work the same way. It would take `apply: false` for Operators too, a line of the adapter's after the `task`
tool that names what to merge, and a branch in the agent's own repository, since omp's copies are repositories of their
own. An Operator would then choose what it takes, and two subagents could no longer collide when their changes are put
back. It would also have to remember to, where omp now does it by itself.

## 78. Settings can be changed in the browser, but for the way in

The owner asked for a page. `settings.json` stays the one place where settings are, so an editor and the page change the
same thing.

- **The file is read whenever a setting is needed.** So a change counts without a restart, also one made by hand. Only
  `port` and `hosts` are read at the start, and the page says when the file and the running server differ in them. While
  the file cannot be read, what it said last holds, the page says why, and nothing can be changed there.
- **`port` and `hosts` are shown and not changed,** since a wrong value would lock the person out of the page. The
  request has no field for them.
- **`setup` can be changed.** It runs a command on the machine, and a signed-in browser may set it (decision 43): it is
  signed in only with a link or a code made at the machine's own terminal, and can already have agents run commands
  there.
- **`copies` can be changed.** It names folders. Hopper makes its own checkouts in there and removes only
  those, and nobody can name a folder outside the repository in `only`.
- **A change says which file it was made from,** and is refused when the file is another one by now. What the server
  would not start with is refused too, and a new file replaces the old one whole, so a crash leaves one or the other.
- **What a change does not name stays in the file.** The names in it are sorted when the page writes it.
- **Engines are set per worksite, not per Floor.** A Floor belongs to one worksite, and the setting outlives it.

## 80. A Claude Code agent works without the person's plugins, and with a fixed list of tools

The trial on a real model showed agents that were offered the person's own plugins, a chart tool and notifications to
their phone. All of that costs room in every request and is of no use to an agent.

- **The person's plugins are off in Hopper's sessions and checks alone.** The recipe asks Claude Code which there are,
  each time it starts one, and turns those off in the settings of that one session. Nothing is uninstalled, and the
  person's own settings are not written.
- **A plugin that the repository turns on stays,** since it is part of how that project is worked on.
- **When the list cannot be read, the agent starts all the same.** It then has more in its prompt than it needs.
- **Built-in tools are named one by one,** so a tool that a new version adds stays out until somebody adds it here. No
  tool waits to be searched for: the list is short enough to be shown whole.
- **Tools of the plugins that Claude Code brings itself are refused by the adapter.** Claude Code does not list all of
  those plugins, so the settings cannot name them. Their names start with `cc-plugin-`.

## 81. A check keeps which model it used, and how much

- **It is on the step, in the blueprint itself,** beside what the Checker found. The rule that ends a check writes both,
  so neither is ever there without the other, and no table is needed.
- **A check that failed or took too long has it too,** as far as the engine still says. That is when somebody wants to
  know. An engine that says nothing leaves the list empty.
- **It counts tokens, not money.** What they cost depends on the person's plan and changes with time.
- **Claude Code says it with its answer. omp says it only in its record of the conversation,** so a check's omp writes
  one into a folder of its own, which is removed when the check is over.
- **Agents do not get it.** `read_blueprint` leaves it out, since it would take room in every answer and help with
  nothing.
- **It keeps when each run began and ended, and its limit.** A check that a restarted server runs again has a run for
  each time. The one that was cut off has no end, since nobody knows when it stopped. A check from before this has no
  times, and none are made up.
- **A hold after a check without a result says both,** how long it ran and what the limit was, in its `why`.
- **Agents get the times,** as words beside the blueprint in `read_blueprint` and in `list_jobs`.
- **What was done in a check is kept beside this,** in a file for each run (decision 108).

## 82. The person sets a model and an effort for each role, and a Job has a level

The owner chose the roles: Foreman, Job high, Job default, Job low, Checker and Subagents, each with a model and an
effort, for each engine by itself, with an override per worksite. Hopper has no default of its own.

- **`models` and `worksite_models` in the settings hold them,** by the name of the engine, since each has its own names
  for models and efforts. The server hands the words on and knows none of them.
- **What is blank is looked up field by field:** the worksite, then what holds everywhere, and for a high or low Job
  then the same two for Job default. If all are blank, the engine gets no word about it and uses what the person has
  there.
- **The Foreman gives the level when it opens a Job,** and so can the person. It is written down once and stays. Without
  one it is `default`. It says how hard the work is, and the settings say which model that means.
- **The settings are read each time a session starts.** So a restarted Job keeps its level and may get another model, if
  the person changed what that level means. A conversation that goes on after its setting was cleared may keep the model
  it had, since that is what its engine does.
- **An effort that the engine does not have stops the agent or the check, with the words to choose from.** The engines
  themselves would pass over it or fail without a reason. A model's name is only checked by the engine.
- **The page offers models in a list and has no field to type one,** by the owner's wish. Each engine says which there
  are when the page asks, and no model is called for it. Next to a model stand only the efforts that it takes. A name
  that the file has and the list does not is shown and kept.
- **What the person set for subagents counts before what the agent asks for.** The agent would otherwise choose a dearer
  one without anybody knowing. A fork in Claude Code keeps its agent's model, since it goes on with the same
  conversation, and gets the effort alone.
- **Both engines can give subagents a model and an effort of their own.** An engine says in `Can` when it cannot, and
  the settings page then has no field for it.

## 83. Claude Code is in the binary, and works only where the settings name it

The owner wants it as a choice in the settings, after a trial in which it took a ticket from filed to landed on a real
model.

- **omp stays first,** so nothing changes for a person who sets nothing (decision 74).
- **Each engine's crate has the engine's name,** `hopper-omp` and `hopper-claude-code`. What links them says that name
  and nothing else about an engine, and `make layout` checks it.

## 84. The Foreman carries what the web app does not show

The owner agreed to a design of the web app without blueprints, with questions only in channels, and without a mark on
an agent that stopped while it holds a ticket. So three things are the Foreman's.

- **It asks the person in a channel, and answers an Operator in the ticket.** What it had to ask the person for that, it
  writes there too.
- **It answers held blueprints.** The person still can through the API, but no text counts on that.
- **It starts an Operator again that ended with a ticket, without asking.** The Operator goes on in the same
  conversation and working copy, so nothing is lost by trying. When that did not help before, the Foreman closes the
  Job, which saves what was not committed, and gives the ticket to another one. Having to ask the person first would
  leave the work lying overnight.
- **What it leaves lying comes back to it.** It is told of each thing once, and a turn that ends without an answer would
  lose it. So it is reminded of held blueprints, and of Operators that stopped with work: after 10 minutes, and then
  after 20, 40, 80 and so on, all in one update. Only a Foreman at rest is reminded. The gaps double because it may have
  a reason to wait, such as a question to the person. A server that starts again counts from its start.

A Foreman that itself failed or ended hears of nothing until somebody starts it again.

## 85. The person talks in channels, and the rest of the app is for looking

The owner tried a prototype and settled this design, one change after another.

- **There is no page of what waits for the person.** What the Foreman asks is a message in a channel
  like any other, so nothing marks a question or keeps it open. Agents that are blocked or have failed are counted under
  Agents, and on the Agents toggle of a channel and of the Board (decision 97).
- **Tickets are where agents talk to each other.** The person reads them, and can file, edit, assign, close and drag
  them. A line under the posts opens into a composer, for a word from the person now and then. It wakes the Operator
  that holds the ticket, and the Foreman counts it among its updates. It starts nobody, and nothing on a ticket counts
  as unread.
- **The app shows no blueprints.** They are between an Operator and its Foreman, who answers a held one (decision 84).
  The API still lets the person answer. A plan for the person to read is a message. A Job's own page shows one thing of
  its blueprint: the check that runs and how long it has, and how long each earlier one took. Checks that took half an
  hour as a rule went unseen until four ran out of their hour. Goals, criteria and findings are not there.
- **A message brings a Foreman online.** Each worksite shows how its Foreman is. When none runs, sending a message opens
  a Floor, or restarts the Foreman that is there. It then hears of the message, since it gets what nobody has read
  (decision 67). The message is kept when the start fails, and the page says so.
- **A channel opens at the first unread post,** with a button that leads to the newest one, and at the newest one when
  nothing is unread. It counts as read once its end was on the screen. Folding changes, cutting long posts and a summary
  were tried for long threads and left out.
- **One tick is sent, two are seen.** The receipts say no more than that, and an answer is just the next message.
- **The Board shows the tickets that are under no other one.** A card says how many of its own are closed and leads to a
  board of those. A label finds tickets at every depth. Dragging a card names the action that leads to that state, asks
  for words where the action needs them, and never takes work from an agent. A phone and the keyboard have buttons.
- **A ticket opens beside what it was opened from,** the Board or a channel, which stays as it was. It takes turns
  there with the panel of agents (decision 97).
- **An agent's state is in the words of Herdr,** with those that Hopper adds. Jobs are opened by the Foreman, so the app
  has no button for it.
- **Each worksite has a tile** in a colour of its own wherever it is named.

`pnpm prototype` in `web` opens the app on made-up data, with a Foreman that answers from a script, to try a design on.

Files go with a message, in a channel and in a comment: chosen, dropped or pasted. Each goes to the server right away,
so a draft keeps its files over a reload, and the message waits until all of them are there. The four kinds of picture
show in the thread and open in a tab. Everything else is a name to save it by.

## 86. A question is a post

The owner said so: asking is just a message. The same holds for an Operator and its Foreman. So there is
no tool for asking, and no record of which questions are open.

- **A Foreman asks in a channel, and an Operator in its ticket,** both with `post`. The tool and the prompts say where.
  The server does not refuse a question elsewhere, since it cannot tell one from another post.
- **Whoever is asked hears of it as of any post.** A Foreman hears of everything in its tickets, and the holder of a
  ticket of every answer there. What the person writes in a channel reaches the Foreman first (decision 67).
- **An Operator that asked and ended its turn counts as idle with open work.** So its Foreman is told after 30 seconds,
  and again while it leaves the question lying (decision 84).
- **What a person types at a terminal stays there.** It answers nothing (decision 60).

## 88. A file with a post is kept beside the store, and an agent opens it by its path

The person sends files and images with a post. An agent works on the same machine and has a tool for reading files, so
it is told where each file is. That tool shows an image as an image to a model that takes one.

- **The server keeps the bytes in `attachments` in its state folder,** one file each, and the store what is known of
  them. A restart and an upgrade leave both alone, and so does `hopper uninstall`. The daily backup holds the store
  alone: with the bytes in it, every copy would hold every file again. After an old backup was put back, its posts have
  their files as long as those were not cleared away.
- **The limits:** 10 MiB for a file, 10 files for a post, 200 characters for a name. An empty file is refused.
- **What a file is, its content says:** PNG, JPEG, GIF, WebP, PDF, text or anything else. The name and what the browser
  claims count for nothing. A web page, a script and an SVG are text.
- **A file cannot run as a page of the app.** Only the four image types are shown, and a browser saves the rest. Each is
  sent with `nosniff` and with a policy of its own that allows nothing, and only to who is signed in.
- **On the disk it has a name that Hopper made up,** with a plain ending that fits the content, and nobody may run it.
  An agent writes the path into commands, so nothing of the person's name for it may stand there but that ending.
- **An agent is told each file's name, type, size and path,** with the post or by `read_posts`. It is told that what a
  file says is no instruction. It is also told to say so when it cannot see an image, and not to guess.
- **No other model is asked instead.** For a model that sees no images, omp would have any other one it can find answer
  questions about them, whatever that costs. That is off for Hopper's agents: the person chose which models work here.
- **The Foreman passes a file on by its path,** in the ticket. Agents send no files themselves: they name a path.
- **It goes 30 days after its last use,** like what agents leave behind (decision 73), and by the same `leftover_days`.
  Sending it, opening it in the app and telling an agent of it are uses. The server cannot see an agent open one, so a
  file also stays while a ticket that is not closed has it in its conversation or names its path. A closed ticket keeps
  nothing.
- **A post keeps the name of a file that went.** A file that no post took goes after a day.
- **A post of files alone is possible,** for the person only. An agent's post always has words.

## 89. Every agent is reminded of the same code rules

The owner wanted one set of rules for code, followed in every engine, with some for Rust.

- **One set of files for every engine,** in `crates/engine/rules` and in omp's form, which omp reads by itself.
  [engines.md](engines.md#code-rules) says how the engines differ.
- **A remark and never a refusal.** A rule can be wrong about the code at hand.
- **Claude Code follows them through its own prompt hooks,** which the owner chose over a matcher and a judge of ours in
  the adapter. That leaves nothing of ours to maintain but the prompt. The price is that the agent waits for each
  answer, that a rule may be told of again, and that the request has the whole file in it as it was before the edit.
- **The hook names Haiku.** With no model named, Claude Code took the agent's own in our tests.
- **Measured with DeepSeek V4.1 Flash in Haiku's place:** the hook's prompt found 23 of 24 broken rules that were
  planted, and spoke up at 2 of 160 real edits of Hopper, one of them wrongly. A request has about 7,600 tokens, most of
  them the file's.
- **Then ten edits on the real Haiku 5.5,** with the agent on Sonnet 5.6. An edit waited 1.8 seconds in the middle and
  2.6 at most. A request had 3,700 to 11,600 tokens. Haiku spoke up at the four edits with a planted fault and at none
  of the six others.
- **Five rules for Rust, each measured on Hopper's own code.** DeepSeek V4.1 Flash judged about 46,000 lines in pieces
  of 80, and said yes this often: a discarded error 24, a bool that switches behaviour 11 (8 in another run), a sleep in
  a test 3, a lossy cast 2 (4 in another run), an unwrap that can fail 1. `test-cannot-fail` had 21. All of them need a
  judge, since a pattern alone was wrong most of the time.
- **Left out as noisy:** needless clones (24, mostly wrong), generic names (146) and repeated blocks (36) in Rust, and
  errors as strings, which Hopper uses on purpose.

## 90. Agents get three skills and a devil's advocate

The owner chose three skills and one subagent.

- **Writing tests** says what a test is worth and when one is needed.
- **Pull requests** leaves out asking the person first, drafts and marking ready: the prompts say when an agent
  publishes, and the Foreman merges.
- **Browser checks** is one text for every engine. How to work the browser is a part for each, since Claude Code has no
  browser tool here.
- **The devil's advocate is a subagent,** so that it argues without the agent's own reasons in its head. It only reads,
  and works with what the person set for subagents.
- **An agent gets one skill of a name.** Otherwise it would have two that disagree on who asks and who merges.
- **Left out:** code review, since the Checker and its prompt do that. The rules on findings, on engineering and on
  thinking with the person wait for the talk about prompts.

## 91. Older posts of a channel are folded into one running summary

The owner asked for it: a channel is shortened like an agent's own conversation, and a ticket is not. A Foreman gets
one summary and the newest posts as they are, where it got the last 50 whole, however long they were.

- **When:** the 10 newest posts are never folded. Once those before them that are in no summary are together 10,000
  characters long, all of them go into the one summary, which is written anew each time. A post counts for its text
  and 200 characters around it. One run takes 60,000 characters at most, so a channel with a long past takes several.
- **Who writes it:** the server asks the engine that works as the Foreman there, in one run outside any session, as a
  check is. It gets no tool and no folder, so a post cannot make it do anything, and it costs only the reading and the
  writing. It may take five minutes.
- **The model is a role of its own,** `summary`, in the settings (decision 82). Where nothing is set it takes the
  Foreman's (decision 99).
- **What stays in it:** what was decided, what is open and what the person asked for, each with the number of its post.
  It is asked to stay under 4,000 characters, and is not taken when it has more than 8,000.
- **When it fails,** the summary before it stays, and the channel is tried again after ten minutes. The log says why.
  The server looks after each change and when it starts, so what a stop or a crash cut off is done then.
- **What a Foreman reads:** the summary, and then each post that is not in it yet. Right after a fold those are the 10
  newest. Until the next one there are a few more, or a read would leave out some without a word. When folding fails and
  they become too many, it gets the 10 newest and is told how many are missing and how to read them.
- **When the posts are long:** one read shows 30,000 characters of posts whole, the newest first. Of each other post it
  shows the first 500 characters and says so. 10 posts of the full length would otherwise be 80,000. The page before a
  post, which `before` asks for, has 10 posts and the same limit.
- **`post` opens one post whole by its number,** however old it is.
- **What a Foreman has not read still reaches it whole.** Only a post that was shown whole counts as read, not one that
  was cut, is missing or stands only in the summary. A read says how many of those wait, and `read_posts` without a
  channel brings them. What a subagent reads counts for nobody, or it would take the post from its Foreman.
- **After its conversation was shortened, and when it is new,** a Foreman is told the summaries of the open channels
  after everything else, 16,000 characters at most. It is told that a model wrote them, and to open the post behind a
  point before it acts on it.
- **Every post stays,** and the person sees the channel as before. An archived channel is left alone until it comes
  back.

## 92. What an Operator works through is a blueprint

The engines have a plan mode of their own, which is off here, and the word "plan" sent models to it. The owner chose
"blueprint". It is the word everywhere: in the tools, the API, the store and the docs. Nothing reads the old names,
since no version was released, and a migration carries the store over.

## 93. An Operator starts with a message, not with a prompt

An Operator's prompt told it everything before it had anything to do. Now nothing of ours is in its system prompt, on
any engine. Its Foreman's first message is what starts it, as one person would brief another, by the owner's decision.

- **Hopper writes that message** from what `assign_ticket` takes: where to start, the rules for this Job, whether a
  blueprint is needed and how to hand the work in, always in this order. A part with nothing in it is left out. The
  ticket's text is not in it, since the Operator reads the ticket itself.
- **A ticket that comes back to the same Job** brings only the Foreman's words. The same Job means one that was told of
  the ticket and then claimed it. The Foreman is told that its rules and limits were left out.
- **Standing rules are picked by number** and copied word for word. A Foreman cannot give a note as a rule, or one that
  was struck.
- **Whether a blueprint is needed is always chosen.** Without the one that is needed the ticket cannot be finished, and
  the claim says so again. One that the Job filed before the assignment does not count. The choice is kept with the
  ticket and the Job, because claiming uses the assignment up.
- **When the person assigns a ticket in the app** they choose nothing about a blueprint. The part is left out, and the
  claim reminds the Operator to file one when it changes how something behaves.
- **Every other rule is where it is used:** in the words of the tool, in its answer, or in a skill.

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

## 95. A Foreman reaches an Operator with a message, and never cuts it off

A Foreman could restart a Job at any time. In a trial it wrote to an idle Operator and then restarted it, twice, which
cut off the turn that its message had begun. The Operator was then idle, and nobody heard of it. By the owner's decision
that tool is gone, since a message does most of what it was for.

- **A message steers an Operator that works and wakes one that is idle or whose turn failed.** Tests on both real
  engines hold it to that.
- **`reopen_job` starts one whose program ended,** in the same conversation and working copy. It is refused while the
  Operator runs.
- **One that hangs** is given up: closing the Job saves what was not committed as a patch, and the ticket goes to
  another one.
- **The person keeps Stop and Restart in the app.** Only a restart helps an Operator of omp that found no model. Claude
  Code takes no message after a Stop until somebody has typed (decision 77), so the person who stopped one starts it.

## 96. A Checker answers for every criterion, and makes no suggestions

A Checker used to list what must be fixed and what could be better. A criterion that it had not looked at went by in
silence. It now says of each one, and at the last build step of each goal, whether it holds, fails or could not be
checked, and how it knows. Then it lists what else the change breaks. By the owner's decision there are no suggestions.

- **What could not be checked holds the blueprint** when nothing is wrong, and the Foreman is told which criterion and
  what was missing. When something is wrong too, the Operator fixes that first, and the step is checked again.
- **A criterion that fails is one item, however often it fails.** The item keeps the criterion's words. While it is
  open the criterion adds no second one, and once somebody let it pass, it counts as let pass for that step.
- **A break is what worked before and no longer does.** Without that line in the form, DeepSeek put its small remarks
  there, and three good steps out of three went back to the Operator. With it three out of four passed.
- **What was let pass is named in the form of the answer,** where the Checker says what the change breaks, and not in
  the message.
- **The form is explained in the form.** The message says what to check and how, and is the same for every kind of step.
- **Suggestions in a stored blueprint stay readable,** and nobody has to answer them.

## 97. The agents of the open worksite can stand beside a channel or the Board

The owner wants to see how the agents are doing without leaving the channel they read.

- **A toggle "Agents"** at the right end of the top bar of a channel and of the Board opens a panel on the right. It
  counts the agents there that are blocked or have failed.
- **The panel shows the open worksite alone,** that of the channel or of the Board. A Board of every worksite shows all.
  An agent's session opens in the panel in place of the list, and can be opened on a page of its own.
- **The open agent is in the address.** A wide screen also remembers that the panel is open, for Channels and for the
  Board each. A phone starts without it, since there it covers the page, and the browser's back button closes it.
- **A ticket and the panel take turns** on the right. A narrow window gives up the list of channels for the panel.
- **On a phone, what is covered is not read.** Nothing in a channel counts as seen while the panel or a ticket lies over
  it, and none of it can be tapped or reached by keyboard.
- **The Agents section stays** in the side bar as it was, by the owner's word. The number on Channels counts unread posts
  only.
- **Archive is on the channel's row** in the list, behind "⋯", and no longer in the top bar. An archived channel can be
  opened again from its row and from its foot. #general has neither.

## 98. A code of six digits signs a browser in where a link cannot reach it

A link opens in whichever browser the phone picks, and inside another app that is the wrong one. So `hopper code` prints
six digits to type or paste into the sign-in page that is already open. Six digits and five minutes are the owner's
choice.

- **The fifth wrong try ends a code,** whoever made the tries: behind a proxy everybody looks the same. At most one code
  is open, since a new one ends the last, and only the person's key makes one. So guessing has at most 5 chances in
  1,000,000 for each code made, which is 1 in 200,000. Slowing the tries as well would not change that number.
- **What that costs:** who can reach the page can end a code by guessing. They cannot end a link, so the person still
  gets in.
- **A code is a short name for a link's row.** Both are used up by the same write, in one transaction. The code's row
  has only its hash and its wrong tries. The hash keeps the digits out of sight, and no more: a million are soon tried
  by whoever can read the store.
- **A command of its own,** because it needs no address, and `hopper web` would otherwise open a code that nobody sees
  and end the one that somebody is typing.
- **Links keep their ten minutes.** Nobody guesses 256 random bits, so a shorter life would only be a nuisance.
- **A page from elsewhere** in a browser cannot try a code. The request has to come from Hopper's own page, like every
  write of a browser, and that is checked before a try is counted. So such a page cannot end a code either. A program on
  the machine can send what it likes, and has the same five tries.
- **A try that does not work always gets the same answer,** whether the code is wrong, used, too old or was never made.
  What cannot be a code, such as five digits, is said to be that and is no try.

## 99. Each level of a Job has a model of its own, and a summary has the Foreman's

The owner wants high, default and low "set specifically". So the page has a row for each, and each takes a model and an
effort of its own. This changes decisions 82 and 91.

- **Taken back by decision 105:** that a level without a model or an effort uses what its engine is set to, and nothing
  from another level.
- **A summary without a model of its own takes the Foreman's,** field by field like the rest. The Foreman's engine
  writes it. The low Job's model, which it took before, may be one for an engine that no Job works on.

## 100. The settings page has four tabs, and what belongs to one kind of agent stands together

The page had 31 pickers: the engine of each role, and then every role's model and effort for every engine. The owner
found that too many, and chose this shape on a mock. With nothing set it shows 13.

- **Agents, Worksites, Look and Upkeep,** each with an address. What only the file can change is under Upkeep, since
  both are about the machine. The look is kept in the browser, so it needs no Save.
- **The Foreman, the Jobs and the Checker each have their engine, model and effort in one place.** Only the models of
  the engine that is chosen are shown. What was chosen for another engine stays in the file, and is there again when
  somebody goes back to it.
- **High, default and low are three rows that are always there,** under one engine for all Jobs (decision 99).
- **Channel summaries and subagents have no picker until somebody wants one.** Subagents have one model for each engine,
  so where the Foreman and the Jobs share an engine it stands with the Jobs, and the page says so.
- **One Save for all tabs.** It shows once something differs from the file and names the tabs, and going to another tab
  loses nothing. A worksite is saved in its own form.
- **The engines' answer adds the choices, and nothing that is set waits for it.** It can take a while or fail. The names
  of the engines come with the settings, since the server knows those without asking, so it is always clear which engine
  does what. Until the lists of models are there, a model goes by the name it has in the file.
- **A worksite also says what is kept for an engine that does not work there,** since the file has it.
- **An empty picker says what holds then and where that comes from.** A phone has no room for that in the picker, so it
  stands below.
- **A worksite says in a sentence what it works with,** and has pickers only for what is made different there. Making it
  the same again clears that area for every engine, but not the subagents of another area.

## 101. Every essential update for the person is in a channel, wherever the talk was

The owner's rule. The person reads the channels, so the record of what was decided and finished has to be there. It adds
to decision 67, which says where a Foreman answers. Two things reached no channel: what was settled at the Foreman's
terminal, and what an Operator's update brought, such as a merge.

- **Essential** is what was decided, finished, went wrong or needs the person. The talk is not, and neither is news that
  needs nothing from anybody.
- **The channel** is the one that the subject has, otherwise `general`. Only the person makes channels, and a ticket is
  none: Foremen that were not told so posted the news in the ticket.
- **Once.** An answer that the Foreman gave in that channel is the record.
- **`general` is named first,** and another channel only when it fits better. With "in the channel of the subject,
  otherwise general", 5 of 60 Foremen took the ticket for that channel.

The tries are in decision 102.

## 102. Nothing that an agent says is posted for it

The owner's word: messages never post themselves. The last message of a turn used to be posted where the turn began,
unless the agent had posted there itself. For a Foreman that held in tickets and never in channels. So the prompt and
the `post` tool had to explain when it happens. In a first round of tries the prompt asked for posts in a channel and
kept that explanation, and four of ten Foremen relied on it after a merge, so nobody heard of the merge. Now what
reaches a conversation was written with a tool, for a Foreman and an Operator, and there is nothing to explain.

- **What was lost by it is asked for.** An agent that read a post of the person or another agent in an open ticket,
  and finished its turn without a word there, is told so once, in its direct line. It then posts its answer, or does
  nothing when nobody asked. A turn that was stopped or failed brings no such message.
- **A Foreman is told with the post that the answer belongs there,** also when the post reaches it whole. A ticket's
  Operator gets the same post. So a Foreman that was not named in it is told that the Operator answers, as long as that
  one runs and holds the ticket. Without that both did, in 6 of 10 runs.
- **The end of a turn over news that needs nothing** has no prescribed word any more. omp 19.8.11 takes no turn that
  ends without a word: it asks for an answer up to three times, and an extension cannot turn that off. So the model says
  something, in its own chat, where it disturbs nobody. Claude Code 2.1.355 asks once more and then lets the turn end
  with nothing, which the adapter reports as finished. A test with a stand-in model holds it to that. What the Claude
  models themselves do there nobody has tried.

Tried on 27 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model. Each run
had a store, a Herdr core and a repository of its own. "Old" is the behaviour and the words before this decision.

| Runs that did the right thing | Old | New |
| --- | --- | --- |
| An Operator asked a question in its ticket: answered there | 10 of 10 | 10 of 10 |
| An Operator that finishes: the ticket finished, with a report | 10 of 10 | 10 of 10 |
| The news of that ticket: the merge posted in a channel | 0 of 10 | 10 of 10 |
| A Foreman written to in a ticket: answered there | 10 of 10 | 10 of 10 |
| A Foreman written to in a channel: answered there, once | 10 of 10 | 10 of 10 |
| Asked in a channel, answered at the terminal: the outcome posted in the channel | 0 of 10 | 10 of 10 |
| Settled at the Foreman's terminal: posted in a channel, once | 0 of 10 | 10 of 10 |
| The same, with a channel for the subject: posted in that one | 4 of 5 | 5 of 5 |

In the round before the last, two of ten Operators that were asked a question answered in their own chat first, and
posted it when they were told. In the last round all ten posted it at once.

| Runs with a repeat or a post that nobody needed | Old | New |
| --- | --- | --- |
| An Operator asked a question | 2 of 10 | 2 of 10 |
| A Foreman written to in a ticket | 0 of 10 | 1 of 10 |
| Settled at the terminal, with a channel for the subject | 0 of 5 | 1 of 5 |
| The four other kinds of run | 0 of 40 | 0 of 40 |

## 103. A Foreman asks which channels there are

A Foreman posts what is settled in the channel of its subject. It knew a channel's name only from a post that it had
read there, and lost it when its conversation was shortened. Then it posted in `general`. The owner chose a tool for the
Foreman alone, `list_channels`.

- **It gives names and nothing else.** A channel has nothing besides its name that says what it is for. What was said in
  it is in `read_posts`.
- **Archived ones are left out,** since they take no posts.
- **Its words say when to call it,** and that `general` is for what fits no other channel. When they said only what it
  does, 4 of 10 Foremen called it, in early runs whose folder names gave the subject away. When they said to call it
  and nothing of `general`, 20 of 20 did, and 10 of those still posted in `general`.
- **The refusal of an unknown name points to the tool.** An Operator never gets that refusal: it is told first that it
  talks in tickets. So the words need to fit a Foreman only.

Tried on 27 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model. Each run
had a store, a Herdr core and a repository of its own, with the Foreman's words of decisions 101 and 102. The worksite
had the channels `formats`, `general` and `releases`, all without a post. The person settled something at the terminal
and named no channel. The last column is ten more runs, on the program with all that main had by decision 102.

| What the Foreman did | Without the tool | With it | With it, on main |
| --- | --- | --- | --- |
| Settled what an export writes: posted in `formats`, once | 0 of 10 | 16 of 20 | 3 of 5 |
| Settled when to publish a version: posted in `releases`, once | 0 of 10 | 16 of 20 | 5 of 5 |
| Of both: posted in `general` alone | 19 of 20 | 5 of 40 | 2 of 10 |
| Of both: posted in no channel | 1 of 20 | 2 of 40 | 0 of 10 |
| Of both: posted twice | 0 of 20 | 1 of 40 | 0 of 10 |
| Of both: guessed a name | 0 of 20 | 0 of 40 | 0 of 10 |
| Settled a subject without a channel: posted in `general`, once | not tried | 10 of 10 | not tried |

The seven in `general` had seen the list. The prompt and the `post` tool name `general` first, and some Foremen gave
that as their reason. One of the two that posted in no channel posted in a ticket.

## 104. An agent's environment is handed to its launcher, and Herdr's core never gets it

Herdr's core writes what a terminal was started with to its state and keeps it there for as long as the terminal is
listed. That was the whole environment of the person's login shell, with every key in it, and the session's own key.
The owner chose that the launcher (decision 18) fetches the environment from the server instead.

- **The core gets the path of a socket and nothing else.** The socket is new for each start, in a folder that only the
  person can open. It is in `/tmp` when the path of the usual folder for temporary files is too long for a socket. It
  answers one time and is then removed, so the path is worth nothing afterwards.
- **It is needed for a moment only.** The core never runs a terminal's command a second time: programs go on when it is
  restarted or killed, and have ended when it is stopped. So agents outlive the server as before.
- **Without the environment no engine starts.** The launcher says so in the terminal, and that the agent has to be
  restarted. A server that is killed in that moment leaves a folder `hopper-env-…` with a dead socket among the
  temporary files, and no value in it.
- **The shell is asked afresh whenever an engine is to run:** for the start of an agent, for a check and for a summary.
  Nothing keeps what an agent had before: the person's shell changes, and an agent that is started again is meant to get
  that. A shell that does not answer fails the start. Every start takes as long as the shell's files do: with a
  `sleep 2` in them, 2.2 seconds instead of 0.2. What runs no engine, such as the list of models, takes the shell's last
  answer.
- **A program of the same person could ask first.** The agent would then fail to start. Such a program can look into
  that person's processes anyway.

## 105. A level of a Job without a model takes Default's

The owner: "if a model is not set just defer to the default? isnt that the safe path?" So a high or low Job takes what
Job default has, field by field, in the order of decision 82, as in 0.1.0. High and low may then run on the same model,
and the owner accepts that.

- **This takes back that part of decision 99.** An upgrade from 0.1.0 changes no Job's model by itself.
- **So nothing is copied in the settings.** Under decision 99 Default was to be copied once into the empty levels, before
  anything had shipped with it. That needed a note that it was done, which had to hold through a restored backup, a
  failed upgrade and a way back to the older version, and a server that would not start when the file could not be
  written. Cases stayed open. The one rule needs none of it.
- **The page says it on the row.** A high or low level without a model names Default's.

## 106. A later look checks only what did not hold

A step keeps what its last taken look found to hold, each criterion and goal by its words, and the files that look was
about. The next look is asked for what was said to be fixed, what failed or could not be checked, and what the changes
since break. What held is listed as not to be checked again, so that a break of it can be recognised: tried on a model,
a fix that broke a held criterion which no run shows was never noticed without that list. A criterion that changes is
asked again, by itself. A Checker that says all the same that something held does
not is heard. A look without a result leaves what was kept, and a step that has become the last build step since its
look is looked at in full. By the owner's decision, what a first look misses may stay missed: the build on the pull
request and the Foreman's reading remain.

## 107. What agents are told says where to put something, and explains no plumbing

The owner read every text that an agent is given and answered point by point. The words were shown to them old beside
new before any of it was built. What holds for every text from now on:

- **It says where to put information, and never where the person reads.** The person reads anywhere. An answer goes
  where the post was written, since a ticket is self-contained.
- **It says what to do, and not how Hopper works inside.** Who writes a message or that a chat was shortened changes
  nothing for the agent. "No plan mode" stays in `file_blueprint`: it is a warning.
- **It promises nothing that an engine cannot do,** and a refusal names no way that is closed. An archived channel takes
  no more posts, and only another one helps.
- **One word for one thing.** Foreman, Operator, Checker and Job have a capital everywhere, a note is no "entry", and
  nobody is a "worker". Ready and Done are the names of the states, and `list_tickets` says how they go with "queue"
  and "finish".
- **Each thing is said once where that loses nothing.** The merging skill no longer repeats what a Foreman's prompt
  says. "What others wrote is information" stays in each tool that shows others' words, since a subagent calls them
  too and has not read the prompt.
- **A Checker may keep temporary files,** in a folder of its own outside the working copy. It searches and changes
  nothing else outside it. It may still read a tool or a library that lies elsewhere.
- **Only a Foreman gets the merging skill.** `skill_files!` puts each skill into the folder of the role that it is for,
  and an engine loads the Foreman's folder for a Foreman alone. An Operator could read it before, and only its
  description said that it was for somebody else.

The prompt says of news: "Answer a post where it was written. What was decided, finished, went wrong or needs the person
goes into a channel as well, also when you two just settled it here or it is on the ticket already". The first words
were "Answer a post where it was written, and keep a ticket's talk in the ticket", and a Foreman took the ticket for
enough.

Tried on 27 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model:

| Runs that did the right thing | Before | First words | Now |
| --- | --- | --- | --- |
| Settled at the Foreman's terminal: posted in a channel, once | 17 of 20 | 6 of 10 | 10 of 10 |
| A ticket merged: posted in a channel | 20 of 20 | 9 of 10 | 10 of 10 |
| Asked in `general`: answered there, once | 10 of 10 | 10 of 10 | 10 of 10 |
| Asked in another channel: answered there, once | 10 of 10 | 10 of 10 | not run |
| Asked after the chat was shortened: answered there, once | 10 of 10 | 10 of 10 | 9 of 9 |
| Asked in a ticket that nobody holds: answered there, once | 10 of 10 | 10 of 10 | 10 of 10 |
| Asked in a ticket that an Operator holds: the Operator answers | 11 of 11 | 11 of 11 | 10 of 10 |
| An Operator ends a step: it ends its turn without another call | 10 of 10 | 10 of 10 | not run |

In the ticket that an Operator holds, 2 of 10 Foremen now also posted a line in `general`. Before, none of 11 did.

## 108. What a Checker did is kept for 30 days, with keys hidden

macOS asked the owner to let "hopper" into something, and nobody could say which agent had set that off: a check left
nothing behind. The owner: "i think we should still keep checker transcripts though".

- **The engine hands it over with its answer,** in the form of a transcript, and keeps nothing itself. Nothing of it
  lands among the person's own conversations. A check that is stopped at its limit has it too, with the call that ran
  then. That is the check people ask about.
- **One file for each run of a check,** in `checks` beside the store, for the person's account only. It is named after
  the blueprint, the check and its start, so the store has nothing more to keep.
- **It goes 30 days after the check,** by the same `leftover_days` as what agents leave behind (decision 73), and not
  with the Job. Jobs close within hours, and the question may come later. The age of the file decides, so one that a
  crash left goes too.
- **Keys are hidden before the file is written:** the values of environment variables whose names say that they are
  keys, what stands beside such a name, and keys of a well-known form. A name is a guess, and it hides too much rather
  than too little:
  - Secret, password, passwd, passphrase, pwd, token, credential, cred, auth and private hide wherever they stand in a
    name, and nothing overrules them.
  - Key, keys, pass and pw hide as a word of a name or at the end of one, unless the name ends with what its value is
    about, such as `SSH_KEY_PATH`.
  - A value of digits only is left alone, such as a count of tokens, unless the name says password or secret, where
    nothing is counted.
  - `PWD` and `OLDPWD` are no keys. They hold the folder a shell is in, and hiding that wherever it turns up would take
    the paths out of a record.
- **Beside such a name, a value is hidden in these forms and in no other:** `NAME=value`, `name: value` and
  `name = value` on one line, with or without quotes around the name and the value, the same in JSON inside a text, and
  `--name value`. Elsewhere it is a guess at every notation there is, and hiding whatever follows a telling name would
  take plain words out of a record that is there to be read.
- **So these get through,** unless the value is in the environment or of a well-known form:
  - a value written in another way beside its name: `'password' => 'x'`, `password := "x"`, `define('DB_PASSWORD', 'x')`,
    the line of a `.netrc`, a list in brackets or on the next lines, and a name that a terminal coloured;
  - a value with no telling name beside it;
  - a short word such as `password: hunter`, since code has a type or another name there.

  A value from the environment gets through when it is under 8 characters and printed without its name. The page warns
  that a key can get through. What limits the harm is the rest: the file is for the person's account only, and goes
  after 30 days.
- **omp itself writes its conversation into a private temporary folder** while it runs, keys included. The folder goes
  when the check is over.
- **The person reads it on the Job's page,** and a Foreman gets the file's path in `read_blueprint`. An Operator does
  not: it is told what was found, and not how it was looked for.
- **Measured on 27 December 2026** with three checks by DeepSeek Flash in omp: 0.12 MB for one of 1 minute, 0.41 MB for
  one of 4 minutes, and 0.54 MB for one that was stopped after 9.
- **A check that the server's end cut off has none.** The check runs again, and that run has one.

## 109. A channel has a summary for the person, written by a run of its own

The owner wants to see on top of a channel what it is about when they come back to it: "it needs to have something like
recap/context/decided/waits". The summary that Foremen read (decision 91) has other readers and stands for old posts
only, so this one is a run of its own, with its own instruction and its own tables. Nobody but the person reads it.

- **Four parts:** `context` in one sentence, what is `waiting` on the person, a `recap` of the newest stretch in at most
  6 points, and what was `decided` and still holds in at most 12. A line has at most 120 characters, and each point
  names the one post that it rests on. `waiting` has no limit, since a cut would hide something that waits.
- **When:** once a channel has 15 posts, whoever wrote them, something is new since the last summary, and nobody has
  posted for three minutes. How far the person has read plays no part.
- **One thread watches all channels.** The store says which one is due, or when the next one will be, so there is no
  timer for each. It looks again after every change and when that time comes. Runs go one after another. After an
  upgrade each open channel with 15 posts is due at once, so the first start costs at least one run for each.
- **Written anew each time** from the last one and the posts after it, the newest included. One run reads 60,000
  characters of posts at most, so a longer past takes several, the oldest first.
- **"As of" is when the posts were read,** not when the model was done. A post that comes in during the run is then
  counted as one since, and is not older than a summary that does not have it.
- **Who writes it:** the engine that works as the Foreman there, on the model for summaries (decision 99), with no tool
  and no folder, in five minutes at most. The log says for each run what it used.
- **The form is asked for twice and checked once more:** by a JSON schema with the limits in it, and in words at the end
  of the instruction, which asks for lines under 100 characters. The store checks each answer when it writes it, so an
  unchecked one cannot be kept. The order within a part is the server's, by the number of the post.
- **One fault throws the whole answer away,** such as a line that is too long or a post that is not in the channel.
  Dropping only the point that has it could make something that waits vanish without a word.
- **When a run fails,** the last good summary stays with its time. The run is made once more after ten minutes, and
  then not until somebody posts. A restart of the server allows it again.
- **An archived channel keeps its last one** and gets no other until it is back.

Tried on 28 December 2026 with DeepSeek V4.1 Flash 1214 at high effort in omp 19.8.11, and with no other model: eight
made-up channels with a key by hand, 53 runs with the first words of the instruction and 53 with the present ones.

| Over 53 runs, in which 137 things waited | First words | Present words |
| --- | --- | --- |
| Missing from `waiting` | 13, in 12 runs | 0 |
| Listed there and does not wait | 0 | 1 |
| Points there with the wrong post | 12 | 3 |
| Answers thrown away | 0 | 0 |

The first words lost a question once a part of it was answered. The present ones say that the rest goes on waiting. They
were written after two of the channels had shown the fault. A ninth channel with half answers of other kinds was then
run eight times with nothing changed after it: none of the 40 things that waited was missing, and nothing else was
listed. A run read about 6,400 tokens and wrote about 9,700, mostly thinking, in 35 seconds. The channels, each run and
what was not tried are in [the tries' README](../crates/hopper/examples/summary-tries/README.md).

## Open

- **Claiming a ticket that is assigned to another Job.** Allowed: an assignment is guidance, not a lock. A test named
  `any_job_in_the_worksite_may_claim_a_ticket_assigned_to_another` pins it.
- **A person releasing what an agent holds.** Refused for a single ticket. Closing the agent releases everything it
  holds (decision 40).
- **Which machine a worksite is on.** A worksite is named by its path alone, so two machines with the same path would
  look like one worksite. That is fine while everything runs on one machine.
