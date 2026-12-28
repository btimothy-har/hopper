---
status: active
areas: [crates/server, crates/store]
amended_by: [86]
---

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
