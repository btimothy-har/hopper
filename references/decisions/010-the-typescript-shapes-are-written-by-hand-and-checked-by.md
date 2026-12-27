---
status: active
areas: [crates/protocol, web]
---

## 10. The TypeScript shapes are written by hand and checked by examples

A generator would add a build step and types nobody wants to read. Instead a Rust test writes one example of each shape,
and every closed set of words, into a TypeScript file that names the type each must satisfy. The web app's type check
fails when a field, a form or a word differs on either side.
