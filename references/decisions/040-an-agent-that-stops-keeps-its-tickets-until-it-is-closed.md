---
status: active
areas: [crates/domain, crates/server]
---

## 40. An agent that stops keeps its tickets until it is closed

An agent keeps its id, its working copy and its conversation when it runs again, so it goes on where it was. Until then
it shows as ended with open work. Closing it releases what it holds and takes back what is assigned to it.
