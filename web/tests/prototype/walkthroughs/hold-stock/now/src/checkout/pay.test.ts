import { pay, startPaying } from "./pay";

test("a good card pays the order", async () => {
  expect(await pay(ana, goodCard)).toEqual({ ok: true });
});

test("the last packet goes to one of two people", () => {
  stock(silverNeedle, 1);
  expect(startPaying(ana)).toHaveProperty("endsAt");
  expect(startPaying(ben)).toEqual({ soldOut: silverNeedle });
});

test("the second declined card frees the packet", async () => {
  stock(silverNeedle, 1);
  startPaying(ana);
  await pay(ana, declinedCard);
  expect(freeOf(silverNeedle)).toBe(0);
  await pay(ana, declinedCard);
  expect(freeOf(silverNeedle)).toBe(1);
});

test("a page left open frees the packet after 15 minutes", () => {
  stock(silverNeedle, 1);
  startPaying(ana);
  clock.forward({ minutes: 15 });
  expect(freeOf(silverNeedle)).toBe(1);
});

test("nothing is charged once the hold is over", async () => {
  startPaying(ana);
  clock.forward({ minutes: 16 });
  expect(await pay(ana, goodCard)).toEqual({ ok: false, why: "too-late" });
  expect(provider.charges).toEqual([]);
});
