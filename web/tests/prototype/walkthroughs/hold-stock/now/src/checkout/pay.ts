import { db } from "../db";
import { TRIES_BEFORE_TRANSFER } from "../settings";
import { hold, isHeld, release } from "../stock/holds";
import { takeFromStock } from "../stock/take";
import { provider } from "./provider";

/** Runs when the pay page opens. */
export const startPaying = (order: Order) => hold(order, Date.now());

export async function pay(order: Order, card: CardToken) {
  if (!isHeld(order.id, Date.now())) {
    return { ok: false, why: "too-late" };
  }

  const answer = await provider.charge(order.total, card, { once: order.id });
  if (!answer.ok) {
    if (answer.tries >= TRIES_BEFORE_TRANSFER) release(order.id);
    return { ok: false, why: answer.reason };
  }

  db.transaction(() => {
    takeFromStock(order);
    release(order.id);
  });
  return { ok: true };
}
