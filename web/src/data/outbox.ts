import type {
  ActOnText,
  KeepTextComment,
  OutboxNumber,
  OutboxStage,
  OutboxStanding,
  OutboxText,
  TextComment,
  WorksiteKey,
} from "../wire";
import { isGone, queries } from "./api";
import { put } from "./comments";
import { api, cache, isLate } from "./index";

/** What a press in this tab makes of a text, by its name. */
const own = new Map<string, { isIt: (text: OutboxText) => boolean; until: number }>();
const nameOf = ({ worksite, number }: Pick<OutboxText, "worksite" | "number">) =>
  `${number}:${worksite}`;

/** Whether a text stands as it does because of a press in this tab. The feed can be faster than the answer. */
export function isOwnDoing(text: OutboxText): boolean {
  const doing = own.get(nameOf(text));
  return doing !== undefined && performance.now() < doing.until && doing.isIt(text);
}

/** Runs something that the person pressed for. What looks like it a moment later is taken for it too. */
async function doing<T>(
  text: Pick<OutboxText, "worksite" | "number">,
  isIt: (text: OutboxText) => boolean,
  run: () => Promise<T>,
): Promise<T> {
  const name = nameOf(text);
  own.set(name, { isIt, until: Number.POSITIVE_INFINITY });
  try {
    const done = await run();
    own.set(name, { isIt, until: performance.now() + 1000 });
    return done;
  } catch (error) {
    own.delete(name);
    throw error;
  }
}

/** How a text stands after each act. */
const BECOMES: Record<ActOnText["action"], OutboxStage["state"][]> = {
  approve: ["approved"],
  stop: ["waiting"],
  send_back: ["returned", "taken_back"],
  refuse: ["refused"],
  settle: ["sent", "not_sent"],
  edit: ["waiting"],
};

/** Decides about a text, and shows at once what the server then has: the feed says so too, but it may be down. */
export async function actOnText(
  worksite: WorksiteKey,
  number: OutboxNumber,
  act: ActOnText,
): Promise<void> {
  const query = queries.outboxText(worksite, number);
  try {
    const isIt = ({ standing }: OutboxText) =>
      BECOMES[act.action].includes(standing.stage.state) &&
      (act.action !== "edit" || standing.version === act.on + 1);
    const now = await doing({ worksite, number }, isIt, async () => {
      const answer = await api.actOnText(worksite, number, act);
      cache.put(query, answer);
      return answer;
    });
    const ticket = now.text.ticket.number;
    cache.changed({ id: 0, at: 0, worksite, type: "outbox_changed", number, ticket });
  } catch (error) {
    // It moved on, and the person decides about what is there now.
    if (isLate(error)) cache.again(query.path);
    throw error;
  }
}

/** Writes to the comments of a text. It changes nothing but what waits to be sent. */
function commenting<T>(worksite: WorksiteKey, number: OutboxNumber, run: () => Promise<T>) {
  const before = cache.held(queries.outboxText(worksite, number)).data?.text.standing;
  const stands = ({ version, stage }: OutboxStanding) => `${version} ${stage.state}`;
  const isIt = ({ standing }: OutboxText) =>
    before !== undefined && stands(standing) === stands(before);
  return doing({ worksite, number }, isIt, run);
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
  await commenting(worksite, number, async () => {
    const kept = await api.keepTextComment(worksite, number, comment);
    alter(worksite, number, put([kept]));
  });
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
  await commenting(worksite, number, async () => {
    try {
      await api.removeTextComment(worksite, number, comment);
    } catch (error) {
      // Another browser was faster.
      if (!isGone(error)) throw error;
    }
    alter(worksite, number, (comments) => comments.filter((one) => one.number !== comment));
  });
}
