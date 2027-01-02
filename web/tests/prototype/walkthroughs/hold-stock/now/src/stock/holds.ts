import { db } from "../db";
import { HOLD_MINUTES } from "../settings";
import { freeOf } from "./count";

/** Keeps an order's packets while its buyer pays. */
export function hold(order: Order, now: number) {
  return db.transaction(() => {
    release(order.id);
    const short = order.lines.find((line) => freeOf(line.tea, now) < line.packets);
    if (short) return { soldOut: short.tea };

    const endsAt = now + HOLD_MINUTES * 60_000;
    for (const line of order.lines) {
      db.holds.add({ order: order.id, tea: line.tea, packets: line.packets, endsAt });
    }
    return { endsAt };
  });
}

export const isHeld = (order: OrderId, now: number) =>
  db.holds.some({ order, endsAt: { after: now } });

/** Gives the packets back. Twice does no harm. */
export const release = (order: OrderId) => db.holds.deleteWhere({ order });
