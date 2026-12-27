---
status: active
---

Deleted for tidiness, in commit d66c0d8, and not because anything changed.

## 87. A place is called a worksite

The web app said "worksite" and everything under it said "place". The owner chose the word on the screen.

- **It is the word everywhere:** in the code, the store, the API, the settings, what agents read, and the docs.
  `/places` is `/worksites`, `place` in a request or an answer is `worksite`, and `place_engines` and `place_models` are
  `worksite_engines` and `worksite_models`. The decisions above keep the word they were made in.
- **The store is carried over** by a migration that only renames. **Nothing reads the other old names,** since no
  version was released: a settings file with `place_engines` in it is refused until that is renamed.
- **"Floor" is left to the code.** It is one run of a Foreman, and a worksite has many over time, so the two cannot
  share a word. People no longer read it: a Foreman's terminal is `foreman-` and the folder, refusals say "foreman", and
  the API starts one with `POST /api/v1/foremen`. The id stays `floor_id`.
