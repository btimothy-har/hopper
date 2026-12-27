---
status: active
areas: [crates/engine, crates/server]
supersedes: [44]
amends: [61, 67, 84]
---

## 86. A question is a post

The owner said so: asking is just a message. The same holds for an Operator and its Foreman. So there is
no tool for asking, and no record of which questions are open.

- **A Foreman asks in a channel, and an Operator in its ticket,** both with `post`. The tool and the prompts say where.
  The server does not refuse a question elsewhere, since it cannot tell one from another post.
- **Whoever is asked hears of it as of any post.** A Foreman hears of everything in its tickets, and the holder of a
  ticket of every answer there. What the person writes in a channel reaches the Foreman first (decision 67).
- **An Operator that asked and ended its turn counts as idle with open work.** So its Foreman is told after 30 seconds,
  and again while it leaves the question lying (decision 84).
- **What a person types at a terminal stays there.** It answers nothing (decision 60).
