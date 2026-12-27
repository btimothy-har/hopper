---
status: active
areas: [crates/host/rig, scripts]
---

## 120. Nothing builds while tests run side by side

On macOS a test found no fake engine to start. Another group of tests was putting it there anew at that moment. It was
the third fault of the kind in a day, and each had been repaired only where it showed.

- **Why:** cargo puts a program in its place anew also when there is nothing to build. On macOS it takes the old file
  away and copies the new one, so for a moment there is none. The tests built the programs that they start themselves,
  each test program for itself, and the groups of `make test-side-by-side` each asked cargo to build their part again.
- **So everything is built before the first group starts,** by one call of cargo for the whole workspace. That makes the
  examples too, which the tests start. The groups then run the built programs without cargo, each in the folder of its
  package.
- **Who comes later cannot forget it:**
  - One place in the tests runs cargo, `crates/host/rig/src/built.rs`, and `make layout` refuses another.
  - Told that all is built, it builds nothing, and says so when a program is missing.
  - While the groups run, a `cargo` found by name or by `CARGO` only fails and says why.
  - What gets past these is found at the end: the script fails when a built program is not the same file as before.
- **Where it does not hold:** `cargo test` for one crate builds none of the programs of another, so there the tests
  still build for themselves. That is safe for one test program at a time, which builds each before it starts it.
  `make test` and `make engines` run one at a time. Two runs in one working copy are not safe, and nothing refuses them.
- **Why not let the groups go on asking cargo:** asked for a part of the workspace, it compiled crates again that the
  build of the whole had made. In the run that failed, that went on for 8 seconds beside the first tests.
