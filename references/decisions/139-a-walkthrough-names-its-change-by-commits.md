---
status: active
areas: [crates/domain, crates/host, crates/server, crates/store]
---

## 139. A walkthrough shows work in progress, or a change that its maker names by commits

The person often asks about something that is merged, and by then its Job is closed. A new Job starts from the newest
main, which has the change already, so its own diff is empty. The owner: "sometimes the walkthrough will have to be code
on main? so idk the diff could be a PR/series of commits from main".

- **Nothing said means work in progress,** the files as they are now. Everything else is named in `walkthrough.json`
  with `change`: `to` is where it ends, and `from` what it is compared with. The tool keeps its two fields, since every
  agent carries its words all the time.
- **Without `from` it is the first parent of `to`,** so a change that was merged as one commit or with a merge commit
  needs only that commit. With `from` it is where the two parted, as a pull request is compared: what main did since
  stays out, also when main was merged into the branch.
- **All code is that of `to`,** and not of the working copy, which may be anywhere.
- **No change is the same commit twice.** It needs no word of its own, and says which state of the code is shown.
- **Only ids of commits are taken,** in hex digits, before git sees them. A branch moves or is deleted, and a text
  that can be nothing but an id cannot be an option of git either. A branch that is called like an id is not taken for
  one.
- **It may have `pulls`,** the addresses of its pull requests, so that the person gets from the page to each. Hopper
  asks nothing of them, and the page makes "PR #12" of the address. The owner: "one walkthrough could cover a few
  PRs". Several are still one range, with the work of others that lies in between. Work in progress names none, and
  the page takes those of the ticket, since a walkthrough is often made before there is any.
- **The page shows pull requests and nothing else,** one in the same place as several, and nothing where there are none.
  The owner: "i think for PRs just anchor to the multi/many one. one PR = just one. no PR = hide the row." So a change
  has no name: nobody would see it, and an agent would have to write it each time.
- **The full ids are kept,** and go along in an export. The diff itself is kept too, so a commit may vanish later.
- **The answer says what was compared,** with the titles of the newest ten commits. Nothing else shows that a range is
  too narrow or too wide, and a number alone helps only who meant the right one. An empty diff is told and not
  refused: the walkthrough may be about something else.

### A commit is read as it is

All working copies of a repository share its `.git` folder, so any agent in one could have Hopper show the person other
code beside a real commit's id: with `git replace`, it did in a test. So git reads commits, for a walkthrough and for a
remark of the outbox (decision 140), without what a repository can set to change what they hold or which lines are
marked: replacements, grafts, the commit-graph file, the multi-pack index, patterns in paths, and its own diff algorithm
and rename limit.

What can still mislead, since Hopper does not close it:

- **A file of git's object store that somebody wrote over.** Git does not check an object against its id when it reads
  it. `git fsck` does, and reading through it would mean hashing every object that is shown.
  The same holds for a file that somebody added there, such as a pack with an index that lies.
- **A `shallow` file** makes a commit look as if it had no parents. The change is then compared with something else.
  Ignoring the file would break reading in a clone that really is shallow.
- **Attributes and `core.bigFileThreshold`** can make a text pass for a binary file. Its lines are then not shown, and
  no others are.
- **Work in progress is no commit.** A file that was marked in the index as unchanged is shown as it was.
- **What a change is compared with** is the agent's choice, so a line can be marked as added that the pull request did
  not add.

**What else was weighed:**

- **The number of a pull request.** Hopper knows commits and nothing of where they are hosted. An agent finds the
  commit by itself, and the same works in a repository without a remote.
- **Taking the last merge by a guess** when the diff is empty. It would be wrong without anybody noticing.
- **A field for commits to leave out** of a series. Where both touched the same file, no diff shows one without the
  other. The agent takes the narrowest range and says at a stop what belongs to something else.

**The tries:** eight runs of a real model, half on each engine, in a made-up repository without a remote. Nobody told
the agents of ids.

| What was asked for | Compared the right commits |
| --- | --- |
| A change merged as one commit | 2 of 2 |
| Three commits in a row, with work of others before and after | 0 of 2: both went on to the newest on main, one commit too far |
| The same, once the skill said that a change often ends before the newest commit | 2 of 2 |
| Three pull requests, with one of somebody else in between | 2 of 2, with the three addresses and no other |

- **The one in between** was in the diff, and both agents said at a stop that it belongs to something else.
- **Nobody made up an address,** and nobody named a branch.
- **That the answer lists the commits** came with the last four runs. They were right before they read it, so no run
  shows that the list puts a wrong range right.

**What it costs:** the agent has to look up ids. Without a pull request the page does not say which commits it shows. A
walkthrough of a branch is as the branch was when it was made.
