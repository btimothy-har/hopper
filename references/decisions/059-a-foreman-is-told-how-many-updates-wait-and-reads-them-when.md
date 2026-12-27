---
status: active
areas: [crates/server]
---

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
