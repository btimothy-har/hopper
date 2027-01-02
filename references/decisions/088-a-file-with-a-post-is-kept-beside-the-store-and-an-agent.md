---
status: active
areas: [crates/domain, crates/store, crates/server]
---

## 88. A file with a post is kept beside the store, and an agent opens it by its path

The person sends files and images with a post. An agent works on the same machine and has a tool for reading files, so
it is told where each file is. That tool shows an image as an image to a model that takes one.

- **The server keeps the bytes in `attachments` in its state folder,** one file each, and the store what is known of
  them. A restart and an upgrade leave both alone, and so does `hopper uninstall`. The daily backup holds the store
  alone: with the bytes in it, every copy would hold every file again. After an old backup was put back, its posts have
  their files as long as those were not cleared away. The files of a walkthrough are in the store, since they have to
  last as long as it does (decision 136).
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
