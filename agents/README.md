# Agents

One folder per engine. An engine's folder is the only place that may name it, its flags, its files or its session ids,
and `make layout` fails when anything else does.

The contract between the server and an engine is in [references/engines.md](../references/engines.md). In short:

- An engine is started headless. Nobody has to attach to its terminal, and nothing waits for an answer there.
- Tool definitions and their handlers live once, in the server. An adapter only exposes them the way its engine likes.
- The server learns whether an agent is working or idle from the host, never from a call the adapter makes.
- The adapter keeps what only it can do: the agent's identity, picking up messages, handing in the final answer,
  exposing tools, and guarding what the agent may touch.
- A fake engine stands in for a real one in tests, so the seam is tested without any engine installed.

Each engine's folder has two halves, and neither names or uses anything in another engine's folder:

- `recipe` is the Rust half, a crate that the binary links: `hopper-claude-code` and `hopper-omp`. It says how to start
  and resume the engine, reads its transcripts, and asks it one question outside a session. `driving.md` in it is how to
  work a browser there, and `devils-advocate-head.md` the front of Hopper's subagent. The rest of both is in
  `crates/engine`, for every engine.
- `adapter` is TypeScript that runs inside the engine, which loads it as it is, so it has no build. Check it with
  `pnpm install && pnpm check` in its folder.

`pinned` beside them has the exact version of the engine that CI tests with. A person's own may be newer or older.

The tests run the real engine with a stand-in for its model, and are skipped where the engine is missing. Every engine
gets the same ones, of the contract and in the binary as it ships, and has its own for what only it does.
[references/testing.md](../references/testing.md#tests-that-skip-themselves) says how to run them all the same.

## Claude Code

- **Settings and tools:** in `claude-code/recipe/src/lib.rs`. The code rules become hooks in `code_rules.rs`.
- **Adapter:** a plugin with one module, `hooks/adapter.ts`, that imports nothing. Check it with
  `claude plugin validate .` too, where Claude Code is installed.
- **Tests:** two of the contract's, of what a post does after Escape, do not fit it, and it has its own for those
  (decision 77).

## omp

- **Settings and tools:** in `omp/recipe`, `session.yml` for every agent, `foreman.yml` on top for a Foreman, `once.yml`
  for a question, and `subagent-effort.yml` when the person set an effort for subagents. omp reads the code rules
  itself.
- **Adapter:** two extensions that import only Node's own modules: `adapter.ts`, and `subagents.ts` for the model and
  effort that the person set for subagents.
- **Tests:** all of the contract's fit it. One more runs it beside the fake engine.
