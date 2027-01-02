import { pay } from "./pay";

test("a good card pays the order", async () => {
  expect(await pay(ana, goodCard)).toEqual({ ok: true });
});
