---
status: active
areas: [crates/server]
---

## 24. The server listens on this machine alone

A proxy in front, such as `tailscale serve`, brings it to a phone and speaks HTTPS. So Hopper needs no certificate, and
nobody else on a café's network can even connect.

It answers only to names that somebody allowed, since a page on another site can make a browser ask it under that
site's own name. `localhost` and the loopback addresses always count, and `hosts` in `settings.json` names the others.
The list stays as a whitelist, and whoever is signed in may change it, on the settings page or with
`hopper link ADDRESS` at the machine. The owner's reason: anyone who is signed in is trusted anyway. A change counts at
once. Dropping the list was weighed, so that whatever is put in front would work unconfigured, and the owner kept it.
The command is there for a machine without a screen, where no browser can open the page before the first name counts.

A cookie set over HTTPS is marked `Secure`, going by the proxy's `X-Forwarded-Proto`. A client that lies about that
header only spoils its own cookie.
