import { isNew } from "../walkthrough/comments";
import type { Comment, KeepComment, WalkthroughNumber, WorksiteKey } from "../wire";
import { isGone, queries } from "./api";
import { api, cache } from "./index";

// Writes to the comments of a walkthrough. Each shows at once what the server then has: the feed says so too, but it may
// be down.

/** Puts other comments in the place of those that are held, and counts them anew. */
function alter(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
  change: (comments: Comment[]) => Comment[],
): void {
  const query = queries.walkthrough(worksite, number);
  const { data } = cache.held(query);
  if (!data) return;
  const comments = change(data.comments).sort((a, b) => a.number - b.number);
  const unsent = comments.filter(({ sent_at }) => sent_at === null).length;
  const sent = comments.length - unsent;
  cache.put(query, { ...data, walkthrough: { ...data.walkthrough, sent, unsent }, comments });
}

export const put =
  <Of extends { number: number }>(now: Of[]) =>
  (comments: Of[]) => [
    ...comments.filter(({ number }) => !now.some((one) => one.number === number)),
    ...now,
  ];

export async function keepComment(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
  comment: KeepComment,
): Promise<void> {
  const kept = await api.keepComment(worksite, number, comment);
  alter(worksite, number, put([kept]));
}

export async function editComment(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
  comment: number,
  text: string,
): Promise<void> {
  const kept = await api.editComment(worksite, number, comment, { text });
  alter(worksite, number, put([kept]));
}

export async function removeComment(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
  comment: number,
): Promise<void> {
  try {
    await api.removeComment(worksite, number, comment);
  } catch (error) {
    // Another browser was faster.
    if (!isGone(error)) throw error;
  }
  alter(worksite, number, (comments) => comments.filter((one) => one.number !== comment));
}

/** Sends all that wait, those that were kept in another browser too. */
export async function sendComments(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
): Promise<void> {
  const { comments } = await api.sendComments(worksite, number);
  alter(worksite, number, put(comments));
}

export async function readComments(
  worksite: WorksiteKey,
  number: WalkthroughNumber,
  through: number,
): Promise<void> {
  await api.readComments(worksite, number, through);
  const query = queries.walkthrough(worksite, number);
  const { data } = cache.held(query);
  if (!data) return;
  const unread = data.comments.filter((one) => isNew(one, through)).length;
  cache.put(query, {
    ...data,
    walkthrough: { ...data.walkthrough, unread, read_through: through },
  });
}
