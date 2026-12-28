import { once } from "node:events";
import type { AddressInfo } from "node:net";
import { connect, createServer, type Server } from "node:net";
import { setTimeout } from "node:timers/promises";
import { expect, test } from "@playwright/test";
import { Hopper } from "./hopper";
import { claimPort } from "./port";

/** Below this are all the ports of the tests, and their claims. */
const END = 30_000;

/** Fails where somebody else listens. */
async function listen(port: number, address = "127.0.0.1"): Promise<Server> {
  // It hangs up on whoever calls, so that `close` does not wait for a program that looks at every port.
  const server = createServer((call) => call.destroy());
  await new Promise<void>((done, fail) => {
    server.once("error", fail);
    server.listen(port, address, done);
  });
  return server;
}

const close = (server: Server) => new Promise((done) => server.close(done));

/** Some of what this system hands out to whoever asks for any. They are held, so that no two are the same. */
async function handedOut(): Promise<number[]> {
  const held = await Promise.all(Array.from({ length: 100 }, () => listen(0)));
  const numbers = held.map((server) => (server.address() as AddressInfo).port);
  await Promise.all(held.map(close));
  return numbers;
}

test("claims at the same time never share a port", async () => {
  const claims = await Promise.all(Array.from({ length: 8 }, () => claimPort(26_000)));
  expect(new Set(claims.map((claim) => claim.number)).size).toBe(claims.length);
  await Promise.all(claims.map((claim) => claim.release()));
});

test("a claimed port can be bound and no system hands it out", async () => {
  const claim = await claimPort();
  expect(claim.number + 1).toBeLessThan(END);
  expect(Math.min(...(await handedOut()))).toBeGreaterThanOrEqual(END);
  await close(await listen(claim.number));
  await expect(listen(claim.number + 1)).rejects.toThrow("EADDRINUSE");
  await claim.release();
  await close(await listen(claim.number + 1));
});

test("a number that another holds is passed over", async () => {
  // As the other rig holds its claim, and as a program that asked for the very number holds it.
  for (const held of [1, 0]) {
    const first = await claimPort();
    await first.release();
    const other = await listen(first.number + held);
    const next = await claimPort(first.number);
    expect(next.number).not.toBe(first.number);
    await next.release();
    await close(other);
  }
});

test("a number that a program holds on all addresses is passed over", async () => {
  // Such a listener is open to the network, and a person's firewall asks them about it.
  test.skip(!process.env.CI, "this listens on all addresses, which only a run in CI does");
  // macOS lets 127.0.0.1 be bound beside such a listener, which would then lose the connections made to it.
  for (const address of ["0.0.0.0", "::"]) {
    for (const held of [1, 0]) {
      const first = await claimPort();
      await first.release();
      const other = await listen(first.number + held, address);
      const next = await claimPort(first.number);
      expect(next.number).not.toBe(first.number);
      await next.release();
      await close(other);
    }
  }
});

test("a claim is released also while somebody is connected to it", async () => {
  // As a program that looks at every port which opens: it connects, and waits for an answer that never comes.
  const claim = await claimPort();
  const caller = connect(claim.number + 1, "127.0.0.1");
  caller.on("error", () => {});
  await once(caller, "connect");
  // The listener takes the call a moment after the caller is through.
  await setTimeout(100);
  await claim.release();
  caller.destroy();
});

test("a Hopper's port is its own while no server listens on it", async () => {
  const hopper = await Hopper.make("none");
  const number = Number(new URL(hopper.url).port);
  try {
    expect(number + 1).toBeLessThan(END);
    const next = await claimPort(number);
    expect(next.number).not.toBe(number);
    await next.release();
  } finally {
    await hopper.remove();
  }
  // Removed, it holds nothing.
  await close(await listen(number + 1));
});
