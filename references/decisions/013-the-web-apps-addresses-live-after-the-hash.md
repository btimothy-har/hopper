---
status: active
areas: [web]
---

## 13. The web app's addresses live after the `#`

The server answers `/` and nothing else for the app, and a sign-in that ends at `/` needs no special case. The views
decide what an address means, and the server never learns of it.
