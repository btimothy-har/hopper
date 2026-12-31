---
status: active
areas: [crates/domain, crates/store]
---

## 5. Notes are not ticket updates

Talking about a ticket is a post in its conversation and never touches the ticket. Only a named action does.

Posts and ticket changes share one timeline and one id sequence, so their order is never a guess. Channels are for the
person and the Foreman. An Operator talks in its worksite's tickets.

### Numbers

Tickets, notes and posts are numbered by worksite. People and agents quote these numbers, in summaries and tickets too,
so they have to stay when a worksite moves into another store, where a number counted over the whole store may be taken.

- **A post has an id as well,** which the store and the web app know it by. Agents see the number alone, as `id`.
- **Weighed for posts:** a new number in the other store, with the old one kept beside it. Agents would quote the new
  one from then on, so at the second move a post would have two old numbers to keep. The same number could also mean two
  posts of one worksite.
- **What was there keeps its number,** which was its id. So the numbers of a worksite from before have gaps, and the next
  is one more than its highest.
- **What it costs:** a counter for each worksite, and turning a number into an id where an agent names a post.
