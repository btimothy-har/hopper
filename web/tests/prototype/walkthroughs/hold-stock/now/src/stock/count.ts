import { db } from "../db";

/** Packets in stock that nobody is paying for. */
export function freeOf(tea: TeaId, now = Date.now()) {
  const held = db.holds.sum("packets", { tea, endsAt: { after: now } });
  return db.stock.get(tea).packets - held;
}
