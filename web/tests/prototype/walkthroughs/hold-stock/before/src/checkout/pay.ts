import { db } from "../db";
import { takeFromStock } from "../stock/take";
import { provider } from "./provider";

export async function pay(order: Order, card: CardToken) {
  const answer = await provider.charge(order.total, card, { once: order.id });
  if (!answer.ok) return { ok: false, why: answer.reason };

  takeFromStock(order);
  return { ok: true };
}
