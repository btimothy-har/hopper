---
status: active
areas: [web, crates/server]
---

## 137. What an agent made is shown closed off from Hopper, and a walkthrough adds no section to the app

A walkthrough shows what an agent wrote, and some of it is a page with scripts of its own. Whoever looks at it is signed
in, so a script that reached the app could do all that the person can.

- **An agent's page is written into an empty page that the server sends,** `closed-page.html`, with a policy of its own.
  In there scripts run, nothing is loaded, and its origin is its own: no sign-in, no storage and nothing of the app. The
  app hands over the HTML and hears back how tall it is and where its places are, and nothing else. Writing it straight
  into the app's page does not work: what is made there has the app's own policy, which lets no such script run.
- **The app's policy allows frames from itself alone.** A page that is closed off can still send its own frame to another
  address, and could tell that address something in it. This keeps it from leaving.
- **A link to something that runs is only a link.** Showing the running thing in a frame would need the addresses of this
  machine allowed, and then an agent's page could go there as well. On a phone such an address leads to the phone.
- **A diagram is drawn by Mermaid, and only what draws is taken from the result.** Links, pictures, styles and scripts
  are left out, whatever Mermaid lets through. It is loaded when a diagram is shown, since it is larger than the app.
- **The list of walkthroughs is a panel beside the board.** One is mostly opened from its ticket or from a `W12` in a
  post, so the list is for looking something up. A section of its own would take room at the bottom of every phone.

**What it costs:** an agent's page cannot load a library or a font, and has to bring all that it needs. Going between
Before and Now of a running app is not possible in a walkthrough. Pictures of both can show it.
