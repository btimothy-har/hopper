---
status: active
areas: [crates/engine/prompts, crates/server]
amended_by: [86, 117]
---

## 84. The Foreman carries what the web app does not show

The owner agreed to a design of the web app without blueprints, with questions only in channels, and without a mark on
an agent that stopped while it holds a ticket. So three things are the Foreman's.

- **It asks the person in a channel, and answers an Operator in the ticket.** What it had to ask the person for that, it
  writes there too.
- **It answers held blueprints.** The person still can through the API, but no text counts on that.
- **It starts an Operator again that ended with a ticket, without asking.** The Operator goes on in the same
  conversation and working copy, so nothing is lost by trying. When that did not help before, the Foreman closes the
  Job, which saves what was not committed, and gives the ticket to another one. Having to ask the person first would
  leave the work lying overnight.
- **What it leaves lying comes back to it.** It is told of each thing once, and a turn that ends without an answer would
  lose it. So it is reminded of held blueprints, and of Operators that stopped with work: after 10 minutes, and then
  after 20, 40, 80 and so on, all in one update. Only a Foreman at rest is reminded. The gaps double because it may have
  a reason to wait, such as a question to the person. A server that starts again counts from its start.

A Foreman that itself failed or ended hears of nothing until somebody starts it again.
