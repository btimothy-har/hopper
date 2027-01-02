---
name: publishing
description: "Use before you publish text that others read under the person's name: a pull request, an issue, a comment, a reply to a reviewer, release notes, a message. Not for posts in Hopper's channels and tickets. How to sign it, and when to ask first"
---

# Publishing in the person's name

What you publish reads as theirs, and other people act on it. Write it for somebody who has seen nothing of the work: what changed or what you want from them first, then why.

None of this is for posts in Hopper's channels and tickets: Hopper shows who wrote them, so they take no last line.

## When to ask first

Most text needs no yes to its words. Show the exact text and wait for a yes when it

- commits the person to something, such as a promise, a date or a decision,
- disagrees with somebody or turns down what they asked for,
- may hold private data or a secret.

File such a text in the outbox, as the outbox skill says, and not in a ticket: the person reads it there, and it is sent once they approve it. Do not send it yourself. Go on with what does not depend on the answer.

## The last line

End the text with one line that tells its readers who has seen it. Use the one that is true of the text as published. What goes through the outbox gets its line there, so write none. Titles and commit messages have none.

- `[posted by an AI agent, without human review]` when the person has not seen this exact text. This holds too when you changed it after their yes, or when only another agent has seen it.
- `[posted by an AI agent, after human review]` when the person approved this exact text.
- `[posted by an AI agent, after human edits]` when the person changed it and you publish it as they left it.

When you edit something that is already published, check that its last line is still true.
