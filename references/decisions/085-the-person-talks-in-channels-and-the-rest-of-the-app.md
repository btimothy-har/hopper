---
status: active
areas: [web]
supersedes: [41, 48, 52]
amends: [65]
---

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
