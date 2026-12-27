---
status: active
areas: [crates/server]
---

## 24. The server listens on this machine alone

A proxy in front, such as `tailscale serve`, brings it to a phone and speaks HTTPS. So Hopper needs no certificate, and
nobody else on a café's network can even connect. `hosts` in `settings.json` names what it may be reached under. A
cookie set over HTTPS is marked `Secure`, going by the proxy's `X-Forwarded-Proto`. A client that lies about that header
only spoils its own cookie.
