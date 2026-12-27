---
status: active
areas: [crates/hopper, crates/host/src/terminals]
---

## 62. `hopper open` is the one way in, and what it shows is a view

One command, without a folder, by the owner's word: `hopper open` opens the Foreman of the current folder and starts
whatever is missing before. The command that signs a browser in is `hopper web` for that.

- **Which folder.** The repository around the current one: its main checkout, also from a Job's copy. When a folder
  inside it is a worksite already, the nearest one counts. Outside git it is the folder itself.
- **In a workspace of Herdr's app** the Foreman gets a tab, the first one, with its Operators listed below it by their
  Jobs' names and with their state. Jobs come and go there by themselves. Asked again, the same tab is shown, in
  whichever workspace it is.
- **The tab is a view,** a terminal of its own that is attached to the agent's, and so is each Operator below it. Tried
  in a scratch Herdr: closing a tab ends its terminal, and which terminal another one belongs below is set once, at its
  start. With the agents themselves there, a closed tab would end the Foreman, and after each restart of the Foreman its
  Operators would be gone from the list. Views cost one small program for each agent.
- **An agent that ended** stays in the list, as one that needs the person, and Enter in its view starts it. `hopper
  open` starts the Foreman and no Operator.
- **In any other terminal** it attaches to the Foreman, and `hopper open JOB` to an Operator. A restart moves the person
  to the new terminal. An agent that ends while they are there is not started again, since they may have ended it.
  Until the new one is there, their own terminal keeps every key as it was pressed. In its usual mode it would turn Enter
  into a line feed, which engines take for a new line, and what was typed would wait in the agent's input.
- The server says which terminal an agent is in, and in which core. The core that the person's own terminal belongs to
  may be another one.
- It never installs anything. It starts a server that is installed, and otherwise says which command installs it.
