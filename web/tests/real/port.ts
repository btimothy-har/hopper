/**
 * The port of a test's server. It is written into the settings before a server listens on it, and each server of a
 * test listens on it anew, so that in between nothing holds it.
 *
 * No system hands out a port below 32768 by itself (Linux starts there, macOS at 49152), so only a program that asks
 * for that very number can take one of those. What keeps two tests apart is a listener on the port above, held until
 * it is released: the system frees it when the test is killed. The Rust rig claims the same way, in
 * `crates/host/rig/src/port.rs`, so the two have to agree on the numbers.
 */
import { connect, createServer, type Server } from "node:net";

/** The server's ports are the even numbers from here, and each claim is the odd one above its port. */
const FIRST = 20_000;
const PAIRS = 5_000;

export interface Port {
  number: number;
  release(): Promise<void>;
}

/** The first pair from `start` on that nobody holds, going on at the lowest after the highest. */
export async function claimPort(
  // Anywhere, so that the next run does not get the port that a client of the last one may still ask.
  start = FIRST + 2 * Math.floor(Math.random() * PAIRS),
): Promise<Port> {
  const at = (start - FIRST) / 2;
  for (let step = 0; step < PAIRS; step++) {
    const number = FIRST + 2 * ((at + step) % PAIRS);
    const claim = await listen(number + 1);
    if (!claim) continue;
    const port = await listen(number);
    if (port) {
      // Let go at once, for the server.
      await close(port);
      return { number, release: () => close(claim) };
    }
    await close(claim);
  }
  throw new Error("no port is free from 20000 to 29999: end the programs that listen there");
}

/** `null` where somebody else listens. */
async function listen(port: number): Promise<Server | null> {
  // Held on this address by another, such as a rig's claim, which is not to be asked: nobody there takes a call.
  const first = await bind(port);
  if (!first) return null;
  await close(first);
  // macOS binds this address beside a program that listens on all of them, so ask whether anybody answers.
  return (await isRefused(port)) ? bind(port) : null;
}

function bind(port: number): Promise<Server | null> {
  // Hangs up on whoever calls: `close` waits for every call that was taken, and some programs connect to each port that
  // opens and then wait for an answer.
  const server = createServer((call) => call.destroy());
  // A test that fails before it releases its claim still ends.
  server.unref();
  return new Promise((done, fail) => {
    server.once("error", (why: NodeJS.ErrnoException) =>
      why.code === "EADDRINUSE" ? done(null) : fail(why),
    );
    server.listen(port, "127.0.0.1", () => done(server));
  });
}

function isRefused(port: number): Promise<boolean> {
  const call = connect({ port, host: "127.0.0.1", timeout: 1000 });
  return new Promise((done) => {
    const answer = (refused: boolean) => {
      call.destroy();
      done(refused);
    };
    call.once("connect", () => answer(false));
    call.once("timeout", () => answer(false));
    call.once("error", (why: NodeJS.ErrnoException) => answer(why.code === "ECONNREFUSED"));
  });
}

function close(server: Server): Promise<void> {
  return new Promise((done, fail) => server.close((why) => (why ? fail(why) : done())));
}
