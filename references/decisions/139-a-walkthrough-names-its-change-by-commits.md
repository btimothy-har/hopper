---
status: active
areas: [crates/domain, crates/host, crates/server, crates/store]
---

## 139. A walkthrough shows work in progress, or a change that its maker names by commits

The person often asks about something that is merged, and by then its Job is closed. A new Job starts from the newest
main, which has the change already, so its own diff is empty. The owner: "sometimes the walkthrough will have to be code
on main? so idk the diff could be a PR/series of commits from main".

- **Nothing said means work in progress,** the files as they are now. Everything else is named in `walkthrough.json`
  with `change`: a `name` for the page, `to` where it ends, and `from` what it is compared with. The tool keeps its two
  fields, since every agent carries its words all the time.
- **Without `from` it is the first parent of `to`,** so a change that was merged as one commit or with a merge commit
  needs only that commit. With `from` it is where the two parted, as a pull request is compared: what main did since
  stays out, also when main was merged into the branch.
- **All code is that of `to`,** and not of the working copy, which may be anywhere.
- **No change is the same commit twice.** It needs no word of its own, and says which state of the code is shown.
- **Only ids of commits are taken,** in hex digits, before git sees them. A branch moves or is deleted, and a text that
  can be nothing but an id cannot be an option of git either. A branch that is called like an id is not taken for one.
- **It may have `pulls`,** the addresses of its pull requests, so that the person gets from the page to each. Hopper asks
  nothing of them, and the page makes "PR #12" of the address. The owner: "one walkthrough could cover a few PRs".
  Several are still one range, with the work of others that lies in between. Work in progress names none, and the page
  takes those of the ticket, since a walkthrough is often made before there is any.
- **The full ids are kept,** and go along in an export. The diff itself is kept too, so a commit may vanish later.
- **The answer says what was compared,** with the titles of the newest ten commits. Nothing else shows that a range is
  too narrow or too wide, and a number alone helps only who meant the right one. An empty diff is told and not refused:
  the walkthrough may be about something else.

**What else was weighed:**

- **The number of a pull request.** Hopper knows commits and nothing of where they are hosted. An agent finds the
  commit by itself, and the same works in a repository without a remote.
- **Taking the last merge by a guess** when the diff is empty. It would be wrong without anybody noticing.
- **A field for commits to leave out** of a series. Where both touched the same file, no diff shows one without the
  other. The agent takes the narrowest range and says at a stop what belongs to something else.

**The tries:** four runs of a real model, two on each engine, in a made-up repository without a remote. Nobody told the
agents of ids.

- **A change merged as one commit:** 2 of 2 compared that commit and no other.
- **Three commits in a row, with work of others before and after:** 0 of 2. Both began at the right commit and went on
  to the newest on main, one commit too far. One of them said at a stop that this commit is about something else. The
  skill says now that the end is often not the newest commit, which was not tried.

**What it costs:** the agent has to look up ids. A walkthrough of a branch is as the branch was when it was made.
