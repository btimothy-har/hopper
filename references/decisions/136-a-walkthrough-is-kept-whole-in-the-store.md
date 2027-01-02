---
status: active
areas: [crates/domain, crates/protocol, crates/store, crates/server, crates/host, web]
---

## 136. A walkthrough is kept whole in the store, pictures too, and never changes

An agent leads the person through its work, one stop at a time: what was wrong, what is so now, and the code, pictures
or numbers that show it. They comment on any part of it. The owner asked for both to last: "make sure these artifacts
and comments are stored in the db? so they can be referenced and the foreman/operator/human can use them as a shared
store of data".

- **All of one is in the database:** its words, its files and pictures, and the diff. A file with a post is beside the
  store and goes after a while (decision 88). This one is looked up months later, when the branch and the working copy
  are long gone, and it has to be all there or not at all. One transaction writes it.
- **It never changes and is never deleted.** A comment points at a place, and the place has to stay. When the work
  changed, the agent makes another one, and the old one names the newest of its ticket.
- **It has a number in its worksite,** written `W12`, so that people and agents can name it anywhere.
- **The diff is the one of when it was made,** taken from git by Hopper and not written by the agent, so that it cannot
  leave a file out. Files that no stop shows are listed as such.
- **At most 10 MiB for one:** 6 for what the agent made and 4 for the diff. What an agent made too large is refused,
  since it can make it smaller. Nobody can make a change smaller, so a diff is cut and says where: first to what is
  around each change, and then to the file's name. The files that a stop shows are cut last.
- **What an agent writes is read loosely and kept in one tidy form.** An unknown place is told to the agent and not
  refused. What could never be shown is refused, such as a file that is not there.

### Comments

- **The person's comment is in the store from the moment they write it,** so it is there on their phone as well. No
  agent sees it, or that there is one, until the person sends them all at once. Kept in the browser, they would be lost
  with it and be in one place only.
- **Sending makes one post in the ticket's conversation.** It reaches agents in the way that every post does, and no
  second way to hear of something was made. The agent that made the walkthrough hears of it, also when somebody else
  holds the ticket by now. Once its Job is closed, the Foreman alone does: another Operator that took the ticket did not
  make what the comment is about, so the Foreman decides who deals with it.
- **The post names the comments by their numbers,** and their texts stay with the walkthrough, so that each is in one
  place. An agent is handed the texts with the post, each with its place in words, such as `Stop 1, "Time for one
  page", Now, row 2 "second"`.
- **What an agent comments is sent at once.** Only the person collects.

### Nothing is kept that could not move

An import takes a walkthrough only when the rules would make the same of it again (decision 129). One that was kept and
fails there would hold its whole worksite back, and nobody could put it right. It was found once, by a file name that
read differently the second time. So the same check runs on each walkthrough before it is kept.

### What it costs

- **Larger daily backups.** Each holds the whole store, and so every picture again. A hundred walkthroughs of 2 MiB make
  each backup 200 MiB larger, for as many days as `backups` says.
- **A worksite with very much in it can no longer be exported.** The file has a ceiling of 2 GiB, and of 512 MiB for its
  lines, which a diff counts towards. Pictures and other files count only towards the first.
- **Nothing makes room again.** If it becomes too much, somebody has to decide what may go.

**What else was weighed:** the files beside the store, as with posts. The backups would stay small, but a store that was
put back would have walkthroughs without their pictures, and two places would have to agree on what is there.
