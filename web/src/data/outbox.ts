import type { ActOnText, OutboxNumber, WorksiteKey } from "../wire";
import { queries } from "./api";
import { api, cache, isLate } from "./index";

/** Decides about a text, and shows at once what the server then has: the feed says so too, but it may be down. */
export async function actOnText(
  worksite: WorksiteKey,
  number: OutboxNumber,
  act: ActOnText,
): Promise<void> {
  const query = queries.outboxText(worksite, number);
  try {
    const now = await api.actOnText(worksite, number, act);
    cache.put(query, now);
    const ticket = now.text.ticket.number;
    cache.changed({ id: 0, at: 0, worksite, type: "outbox_changed", number, ticket });
  } catch (error) {
    // It moved on, and the person decides about what is there now.
    if (isLate(error)) cache.again(query.path);
    throw error;
  }
}
