---
status: active
areas: [web, crates/server]
---

## 137. What an agent made is shown closed off from Hopper, and walkthroughs have a section of their own

A walkthrough shows what an agent wrote, and some of it is a page with scripts of its own. Whoever looks at it is signed
in, so a script that reached the app could do all that the person can. The owner lets such a page run its scripts "as
long as there's a seal".

- **An agent's page is written into an empty page that the server sends,** `closed-page.html`, with a policy of its own.
  In there scripts run, nothing is loaded, and its origin is its own: no sign-in, no storage and nothing of the app. The
  app hands over the HTML and hears back how tall it is and where its places are, and nothing else. Writing it straight
  into the app's page does not work: what is made there has the app's own policy, which lets no such script run.
- **The app's policy allows frames from itself alone.** A page that is closed off can still send its own frame to another
  address, and could tell that address something in it. This keeps it from leaving.
- **WebRTC is taken out of that page, and every frame with it.** No policy stops WebRTC: Chromium does not know the
  directive `webrtc 'block'`, and packets arrived outside. A page could send what somebody types in it. So the empty page
  removes it before the agent's HTML is written. A frame inside would have it anew, so each one is removed before it
  loads, and what could hide one is not there: shadow trees, `setHTMLUnsafe` and `document.write`.
- **A link to something that runs is only a link.** Showing the running thing in a frame would need the addresses of this
  machine allowed, and then an agent's page could go there as well. On a phone such an address leads to the phone.
- **A diagram is drawn by Mermaid, and only what draws is taken from the result.** Links, pictures, styles and scripts
  are left out, whatever Mermaid lets through. It is loaded when a diagram is shown, since it is larger than the app.
- **Walkthroughs are a section of the app, with a list by worksite.** The list was a panel beside the board for a few
  hours, so that the bar at the bottom of a phone stayed as it was: one is mostly opened from its ticket or from a `W12`
  in a post. The owner saw it and "would put walkthroughs in the left bar, then organise them by repo /worksite". The
  panel is gone, so there is one list.
- **An entry of the list is a number, a title and a time.** At first it also named the ticket and the agent, and said
  "older than W3", with the older ones of a ticket folded under the newest. The owner asked for "more spacing between
  the walkthroughs", found that "a timestamp might be sufficient", and did not understand what "older" means. So the
  five newest of a worksite are shown and "View more" has the rest. Where that hides unread comments, it says so.
- **The diff is beside the stops, in the bar at the top, and is none of them.** It was the last entry of their list,
  marked ±, and Next led to it. The owner: "i think diff shouldn't be a +/- step". It has the whole width there.
- **Only the word "Walkthroughs" gives way where five entries have no room,** on a narrow phone with large text. It is
  broken into two lines there, and the other entries keep their size. With a wide font that is not enough, and the bar
  takes two rows: cutting the words was tried, and then four of five could not be read whole.

**What is left:** a browser may look up the name of an address that a page only mentions, and a name can say something.
It was not tried whether the policy stops that. Such a page knows what its agent wrote and what is typed in it, and
nothing of Hopper. It can also look like anything, a sign-in too.

**What it costs:** an agent's page cannot load a library or a font, and has to bring all that it needs. It has no frames
and no web components with a shadow tree. Going between Before and Now of a running app is not possible in a
walkthrough. Pictures of both can show it. At the bottom of a phone, each entry has less room than it had among four.
