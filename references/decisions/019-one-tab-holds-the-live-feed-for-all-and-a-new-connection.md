---
status: active
areas: [web]
---

## 19. One tab holds the live feed for all, and a new connection reads everything again

A browser allows about six connections to one server, so the tabs share one feed. The leading tab numbers what it passes
on, and a tab that finds a number missing reads everything on its screen again. So does every tab after each new
connection. The app therefore sends no cursor: reading again is right whatever was missed, and it costs a few requests.
