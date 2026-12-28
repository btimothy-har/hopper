---
status: active
areas: [web]
---

## 14. Markdown is taken apart by `marked` and put together by us

`marked` only splits a text into tokens. The app turns each into an element and shows anything it has no element for as
the text it is, so nothing an agent writes can become markup. Links open only for full web and mail addresses. A picture
becomes a link, because loading it would tell its server that somebody is reading.
