---
status: active
areas: [crates/engine/rules, agents]
---

## 89. Every agent is reminded of the same code rules

The owner wanted one set of rules for code, followed in every engine, with some for Rust.

- **One set of files for every engine,** in `crates/engine/rules` and in omp's form, which omp reads by itself.
  [engines.md](../engines.md#code-rules) says how the engines differ.
- **A remark and never a refusal.** A rule can be wrong about the code at hand.
- **Claude Code follows them through its own prompt hooks,** which the owner chose over a matcher and a judge of ours in
  the adapter. That leaves nothing of ours to maintain but the prompt. The price is that the agent waits for each
  answer, that a rule may be told of again, and that the request has the whole file in it as it was before the edit.
- **The hook names Haiku.** With no model named, Claude Code took the agent's own in our tests.

### Measured

- **Measured with DeepSeek V4.1 Flash in Haiku's place:** the hook's prompt found 23 of 24 broken rules that were
  planted, and spoke up at 2 of 160 real edits of Hopper, one of them wrongly. A request has about 7,600 tokens, most of
  them the file's.
- **Then ten edits on the real Haiku 5.5,** with the agent on Sonnet 5.6. An edit waited 1.8 seconds in the middle and
  2.6 at most. A request had 3,700 to 11,600 tokens. Haiku spoke up at the four edits with a planted fault and at none
  of the six others.
- **Five rules for Rust, each measured on Hopper's own code.** DeepSeek V4.1 Flash judged about 46,000 lines in pieces
  of 80, and said yes this often: a discarded error 24, a bool that switches behaviour 11 (8 in another run), a sleep in
  a test 3, a lossy cast 2 (4 in another run), an unwrap that can fail 1. `test-cannot-fail` had 21. All of them need a
  judge, since a pattern alone was wrong most of the time.
- **Left out as noisy:** needless clones (24, mostly wrong), generic names (146) and repeated blocks (36) in Rust, and
  errors as strings, which Hopper uses on purpose.
