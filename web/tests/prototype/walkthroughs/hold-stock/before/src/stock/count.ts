import { db } from "../db";

/** Packets in stock. */
export function freeOf(tea: TeaId) {
  return db.stock.get(tea).packets;
}
