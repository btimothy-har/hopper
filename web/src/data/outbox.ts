import type { ActOnText, KeepTextComment, OutboxNumber, TextComment, WorksiteKey } from "../wire";
import { isGone, queries } from "./api";
import { put } from "./comments";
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

/** Puts other comments in the place of those that are held, and counts them anew. */
function alter(
  worksite: WorksiteKey,
  number: OutboxNumber,
  change: (comments: TextComment[]) => TextComment[],
): void {
  const query = queries.outboxText(worksite, number);
  const { data } = cache.held(query);
  if (!data) return;
  const comments = change(data.comments).sort((a, b) => a.number - b.number);
  const unsent = comments.filter(({ sent_at }) => sent_at === null).length;
  cache.put(query, { ...data, text: { ...data.text, unsent }, comments });
}

export async function keepTextComment(
  worksite: WorksiteKey,
  number: OutboxNumber,
  comment: KeepTextComment,
): Promise<void> {
  const kept = await api.keepTextComment(worksite, number, comment);
  alter(worksite, number, put([kept]));
}

export async function editTextComment(
  worksite: WorksiteKey,
  number: OutboxNumber,
  comment: number,
  text: string,
): Promise<void> {
  const kept = await api.editTextComment(worksite, number, comment, { text });
  alter(worksite, number, put([kept]));
}

export async function removeTextComment(
  worksite: WorksiteKey,
  number: OutboxNumber,
  comment: number,
): Promise<void> {
  try {
    await api.removeTextComment(worksite, number, comment);
  } catch (error) {
    // Another browser was faster.
    if (!isGone(error)) throw error;
  }
  alter(worksite, number, (comments) => comments.filter((one) => one.number !== comment));
}
