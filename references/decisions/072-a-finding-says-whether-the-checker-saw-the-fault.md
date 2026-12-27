---
status: active
areas: [crates/domain, crates/engine]
---

## 72. A finding says whether the Checker saw the fault

Something that must be fixed was plain text, so an Operator could not tell a test that fails from a guess. It now
carries what is wrong, how to see it, and whether the Checker reproduced it or only read the code. The Checker is asked
to run it where that is possible.

- **It is no gate.** A fault that was only read must be fixed too, since some cannot be run.
- **Only the Checker says which it is,** and nothing verifies it. The form of its answer says what the word means.
- **A criterion that fails has no such mark.** The Checker says how it knows (decision 96).
