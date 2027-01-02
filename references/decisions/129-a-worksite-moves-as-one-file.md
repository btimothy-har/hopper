---
status: active
areas: [crates/store, crates/server, web]
---

## 129. A worksite moves to another machine as one file

The owner asked for it, to move a worksite to another machine, "and export things about that worksite". The person
gets one file in the settings. On the other machine they add a worksite with that file and the folder of their clone.

- **A copy, and no sync.** From then on the two are two worksites. Keeping them alike would need an answer to two
  Foremen that hand out the same ticket, and nobody asked for it. Nothing locks the old side: the person stops its
  Foreman.
- **Only into a folder that has nothing yet.** Merging into a worksite with content would have two tickets with one
  number. One that was added and never used counts as empty. There is no choice of parts.
- **Refused where this store has the worksite already,** under whatever folder. Agents and files keep their ids, since
  tickets and posts quote the paths of files, and an id can be there once.
- **Transcripts and check records stay behind.** The owner: "i dont think transcripts are the most important". A
  transcript belongs to an engine, in its own form and under the old path. The Foreman over there starts a new
  conversation with the notes, the board and the channels, as each new Foreman does. The records of checks go after 30
  days anyway (decision 108), and what a check found is in the blueprint.

### The file

Its first line is `hopper-worksite 1`, the number being that of this form. Then come lines of JSON, and the bytes of
the files between them:

1. **The head:** the version of Hopper, the version of the store, when it was made, the worksite's name and old
   folder, and its entries of `settings.json`.
2. **The rows,** a line for each, with the name of its table and its values by column. Where a column holds bytes, as
   for the files of a walkthrough, the line has their number, and they come right after it.
3. **The files of posts,** each as a line with its id and size, and then its bytes.
4. **The end:** the SHA-256 of everything before it. Without that line the file is cut off. The sum finds an accident
   and proves nothing about who wrote the file.

- **Numbers that only the store uses are counted from 1 in the file,** in their old order, and given out anew on the
  other side. So a worksite that is exported again says the same, however many others are in the store.
- **An older file** is put into a store of its own at the version that it names, in a temporary folder, and that store
  is brought up to date by the migrations that an upgrade runs. So there is one way to bring something up to date. **A
  newer file** is refused by the version of the store, with the version of Hopper to install.
- **Weighed:** a SQLite file, which would need the same care and would have SQLite open what a stranger may have made.
  A copy of the whole store with the rest deleted has every token in it until then. An archive such as a tar needs a
  crate, and brings paths that we do not want.

### What goes along

`crates/store/src/moving/rows.rs` names every table and every column, and what each reference points at. A test fails
when the store has one that is not named there. So whoever adds one has to say what becomes of it.

| Table | Goes along | Why, or what of it stays |
| --- | --- | --- |
| `worksites` | Yes | The key is the new folder. `store` stays: it has one value. `identity` was made for this: by it a store knows a worksite again that it has under another folder, also one that has no agents or files yet |
| `floors`, `jobs`, `agents` | Yes | As authors and holders. A Job's working copy stays (`copy_…`), and so does what its Foreman was last told of it (`told_of`) |
| `sessions` | Yes | Receipts name them. `reference` stays, which is the engine's name for a transcript |
| `tickets`, `ticket_waits`, `labels`, `ticket_labels`, `ticket_links` | Yes | |
| `conversations`, `posts` | Yes | `key` stays: it keeps a sender from writing twice, and nobody sends again over there |
| `deliveries` | Yes | Without them each post of the person would count as unanswered. The mark and the tool call stay (`mark`, `taken_call`): they are of a session that ended |
| `attachments` | Yes, when a post has it | With its bytes. One that waits for its post stays, and `used_at` starts anew |
| `summaries`, `channel_summaries` | Yes | |
| `blueprints` | Yes | |
| `scratchpad_entries` | Yes | Struck ones too. `key` stays, as with posts |
| `routines` | Yes | With their next time |
| `walkthroughs`, `walkthrough_files`, `walkthrough_changes`, `walkthrough_comments` | Yes | Whole, with the comments that were not sent. `key` stays, as with posts. Each is held against the rules for a new one |
| `outbox_texts`, `outbox_versions`, `outbox_comments` | Yes | Whole, as with walkthroughs. One that was being sent is "not known" on the other side, and one that was only approved waits again (decision 140) |
| `ticket_briefings`, `ticket_withdrawals` | No | They say what an open Job may do with a ticket, and every Job is closed |
| `counts`, `owed_answers`, `asked` | No | What is in flight for a session that runs |
| `changes` | No | The live feed. The other side writes its own |
| `leftovers` | No | Branches and worktrees on the old machine |
| `former_folders` | No | Folders of the old machine |
| `tokens`, `sign_in_code` | No | They let somebody in |
| `meta` | No | About the store and no worksite |

**A Foreman of another worksite may have filed or written here.** It stays with its worksite, and its words need an
author. One closed Foreman stands in for all of those, and says so on its page. Its id is worked out from the old
folder, so each worksite of a machine has another one. Weighed: taking those Foremen along as they are. Their own
worksite could then not be moved to the same machine, as it would look as if it were there already.

| In `settings.json` | Goes along | Why |
| --- | --- | --- |
| `worksite_engines`, `worksite_models` | Yes | |
| `copies.only` | Yes | Folders in the repository |
| `setup` | Only on the person's word | It is a command that this machine would run |
| `copies.folder` | No | A folder on the old machine. The person is told, and sets one if they want it |
| Everything else | No | About the machine and no worksite: `port`, `hosts`, `backups`, `log_days`, `check_minutes`, `leftover_days`, `engines`, `models` |

### Open Jobs

An export with open Jobs is possible. It names them first and says that what they did not push stays behind. The file
has them as they are. The import closes them in the store that it prepares, with the same code that closes a Job at
any other time: tickets go back to the queue, assignments end, and an open blueprint is stopped. Then it closes the
Foremen. So one place knows what closing means.

**Posts that wait for an agent** all go along where they were written. What becomes of the waiting is what closing does
on one machine too:

- **What the person wrote in a channel or a ticket** and no Foreman has read goes to the first Foreman over there. In an
  archived channel it waits until the channel is back.
- **What waits in a direct line stays with that agent,** which is closed. The new Foreman does not hear of it, so the
  person says it again if it still counts. This is so for the line of a Foreman and for that of an Operator.
- **What agents and Hopper wrote for each other,** such as a report for the Foreman or a note for an Operator, waits for
  nobody any more. It can be read in the ticket, whose state is on the board.

**A routine** keeps its time and its zone. A time that passes while there is no Foreman over there is not made up for
(decision 128).

### What Export gives out, Import takes

The export reads its own file the way an import does, settings too, before it offers it: the same code unpacks it into a
store of its own beside the real one, and that goes again. If something is refused, there is no file. The person hears it
on the old machine, where nothing is lost. They may have wiped that machine by the time an import tells them.

- **A refusal says what kind of thing is wrong,** on both sides, with its number where it has one: "the title of ticket
  12", "note 40", "the name of a file of post 7". It never repeats the text. So somebody can put it right.
  `moving/rows.rs` says for each table what its rows are called and where their number comes from.
- **"Export it again" alone** is said only of a file that is cut off, damaged or changed.
- **Weighed:** leaving out or mending what breaks a rule. The worksite over there would then not be the same, and nobody
  would know.

It costs a few seconds for a large worksite, and room on the disk for a second copy until the check is over. No other
request waits for it.

### What is trusted in it: nothing

A file from another machine may be anybody's, so its content is checked as if a stranger had made it.

- **Only known tables and columns are taken,** and a value never becomes part of a query. The store's own checks and
  references hold for the rows. After that, everything is read the way the server reads it, and what people and agents
  named goes through the rules for new names: a channel, a title, a label, a link, a Job, a routine.
- **No path in it is used.** A file's place on the disk is made from its id, which has one plain form, and its type is
  read from its bytes again. The old folder is only shown.
- **Sizes have a ceiling:** 2 GiB for the file, 10 MiB for each file of a post as ever, 16 MiB for a line and 512 MiB
  for all lines together. It goes to the disk as it arrives and never into memory whole. An export that would be
  larger is refused, since nobody could import it.
- **Numbers have a ceiling** of 1,000,000,000, so that none can use up what is left to count.
- **The set-up command is shown before the import,** and taken over only when the person says so for that import.
- **The words in it are not checked, and cannot be.** Posts in it speak in the person's name to the next Foreman, and
  a routine asks for something every day. So the import tells the person to take only a file that they exported
  themselves.

### One step

The file arrives first, and is checked whole into a store of its own beside the real one. The person sees what is in
it. Only then do they say yes, and what follows touches three places in this order:

1. **The files of posts** are written into the attachments folder, under ids that the store does not know yet.
2. **The rows** go into the store in one transaction, which stays open.
3. **`settings.json`** is replaced in one move, and the transaction is committed.

| It ends | What is left |
| --- | --- |
| While the file arrives, or before the yes | Nothing in the store, the settings or the attachments. The file is in a temporary folder, which is emptied when the server starts and an hour after the file came |
| During 1 or 2 | Files that no post has. A refusal or an error removes them at once. After a crash they go as every file without a post does (decision 88) |
| Between the two parts of 3 | After an error the old settings are put back. After a crash, entries for a worksite that is not there: nothing reads them until that folder is added. Importing again writes them anew |
| After 3 | All of it |

The commit is last because the store is what says that a worksite is there: one that is there has its settings, and
nothing removes a worksite today. Weighed: settings after the commit. A crash there would leave a worksite without its
settings, and it could not be imported again.

What it costs: a second Foreman on the old machine is the person's to stop, and a table added later needs a line in
`moving/rows.rs`, and a thought about whether older files have it.
