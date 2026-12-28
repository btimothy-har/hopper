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

**What a write goes by.** Where the browser sent `Sec-Fetch-Site`, that header alone decides, and only `same-origin`
passes. The browser works it out from the addresses it sees itself, before any proxy, over all redirects, and no page
can set or remove it. So a proxy may change the host, the port and the scheme, with no setting. Where it is missing,
`Origin` has to equal `Host` exactly. A page of another site, another name of the same site or another port says
`cross-site` or `same-site` and is refused. No `X-Forwarded` header is trusted for a write.

A page that points its own name at Hopper or at the proxy (DNS rebinding) can do so over plain HTTP, where browsers send
no `Sec-Fetch-Site`. Where `Host` is kept, or with no proxy at all, its `Origin` equals its `Host`, and the origin check
cannot tell it from Hopper's own page. The list of allowed host names refuses it, before anything else. Where the proxy
rewrites `Host` to this machine's, the list passes it, and the origin check refuses its writes and codes, because
`Origin` and `Host` differ. What this leaves out is in decision 98.

**What the cookie goes by.** It is marked `Secure` when the `Origin` or the proxy's `X-Forwarded-Proto` says HTTPS. A
client that lies about these only spoils its own cookie. Every sign-in is a POST of Hopper's page, a link's too, so that
there is an `Origin` also when the proxy says nothing. Following a link has none.

Weighed for that: to let the link itself set the cookie twice, first without and then with `Secure`, and have the
browser keep the one that is right. By hand, with a throwaway server on 127.0.0.1, WebKit on macOS 27.2.1 and headless
Brave did that over HTTPS, on 127.0.0.1 and over plain HTTP under another name. Firefox gave no result, and an older
Safari was not tried. A browser that does otherwise could not sign in on this machine at all, so it was dropped.
