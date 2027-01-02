import type { OutboxStage, OutboxText, Person, Remark, TextVersion } from "./wire";
import { counted, personName } from "./words";

/** An agent as part of a sentence. */
export const agentName = (agent: Person) =>
  agent.kind === "foreman" ? "the Foreman" : personName(agent);

/** Whether the person can still decide about it. */
export const isOpen = ({ state }: OutboxStage) =>
  state === "waiting" || state === "returned" || state === "not_sent";

/** Whether it is the person's turn. */
export const isWaiting = ({ standing: { stage } }: Pick<OutboxText, "standing">) =>
  stage.state === "waiting" || stage.state === "not_sent" || stage.state === "unknown";

export const isOver = ({ standing: { stage } }: Pick<OutboxText, "standing">) =>
  stage.state === "sent" || stage.state === "refused" || stage.state === "taken_back";

/** What a list says of how a text stands, and the look of it. Nothing where it just waits. */
export function badgeOf({
  standing: { version, stage },
  author,
  unsent,
}: Pick<OutboxText, "standing" | "author" | "unsent">): { words: string; look: string } | null {
  const plain = (words: string, look = "") => ({ words, look });
  switch (stage.state) {
    case "waiting":
      return version > 1 ? plain(`Version ${version}`, "state-ready") : null;
    case "returned":
      return plain(`Back with ${agentName(author)}`);
    case "approved":
    case "sending":
      return plain("Goes out");
    case "sent":
      return plain("Sent", "state-done");
    case "not_sent":
      return stage.told.by === "person"
        ? plain("Not sent", "state-blocked")
        : plain("Sending failed", "state-blocked");
    case "unknown":
      return plain("Not known if sent", "state-blocked");
    case "refused":
      return plain("You said no");
    case "taken_back":
      return plain(unsent > 0 ? `${counted(unsent, "comment")} not sent` : "Taken back");
  }
}

/** When it came to how it stands now. */
export const since = ({ standing: { stage }, version_at }: OutboxText) =>
  "at" in stage ? stage.at : version_at;

/** The last address that a command printed: what it made comes at its end. */
export function linkIn(said: string): { href: string; host: string } | null {
  for (const [found] of [...said.matchAll(/https?:\/\/[^\s<>"'`]+/g)].reverse()) {
    try {
      const { href, host } = new URL(found.replace(/[.,;:!?)\]}]+$/, ""));
      return { href, host };
    } catch {
      // It only began like one.
    }
  }
  return null;
}

/** What Hopper puts at the end of what it sends, which no agent has to know. */
export function lastLine({ author, content }: TextVersion): string | null {
  if (!content.last_line) return null;
  return author.kind === "human"
    ? "[posted by an AI agent, after human edits]"
    : "[posted by an AI agent, after human review]";
}

/** A line of a remark's code. Its number is that of the remark's side, and one of the other side has none. */
export interface RemarkLine {
  sign: string;
  text: string;
  number: number | null;
}

export function linesOf({ code, side, first }: Pick<Remark, "code" | "side" | "first">) {
  const other = side === "now" ? "-" : "+";
  let next = first;
  return code.map((line): RemarkLine => {
    const sign = line.slice(0, 1);
    return { sign, text: line.slice(1), number: sign === other ? null : next++ };
  });
}
