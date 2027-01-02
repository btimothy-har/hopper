import { useEffect, useMemo } from "preact/hooks";
import { goingOnFrom } from "../../changes";
import { actOnText } from "../../data/outbox";
import { useDraft } from "../../drafts";
import { isOpen } from "../../outbox";
import type { OutboxDetail, TextContent, TextVersion } from "../../wire";

/** The words of a version as the person has them so far. */
interface Words {
  /** The number of the version that they are made from. */
  on: number;
  text: string;
  /** In the order of its remarks. One without words is left out. */
  remarks: string[];
  /** What they have for remarks that are not in this version any more, to take the words from. */
  homeless?: { where: string; text: string }[];
  /** Put aside to read the version that came meanwhile. */
  isAside?: boolean;
}

export interface Editing {
  /** Nothing while nobody edits. */
  words: Words | null;
  /** The version that the words are made from. */
  version: TextVersion;
  /** A newer one came meanwhile, so they cannot be saved on this one. */
  isLate: boolean;
  /** Whether words wait that were put aside. */
  hasAside: boolean;
  begin: () => void;
  write: (next: Partial<Pick<Words, "text" | "remarks">>) => void;
  putAside: () => void;
  drop: () => void;
  save: () => Promise<void>;
}

/** Nobody but this page writes it, but what a browser stored can be from before an upgrade. */
function readWords(stored: string): Words | null {
  try {
    const { on, text, remarks, homeless, isAside } = JSON.parse(stored) as Partial<Words>;
    if (typeof on !== "number" || typeof text !== "string" || !Array.isArray(remarks)) return null;
    if (!remarks.every((one) => typeof one === "string")) return null;
    return {
      on,
      text,
      remarks,
      isAside: isAside === true,
      homeless: Array.isArray(homeless) ? homeless : [],
    };
  } catch {
    return null;
  }
}

const wordsOf = ({ number, content }: TextVersion): Words => ({
  on: number,
  text: content.text,
  remarks: content.remarks.map(({ text }) => text),
});

/** The remarks that the person has other words for, by their numbers. */
const reworded = ({ remarks }: TextContent, words: Words) =>
  remarks.flatMap(({ text }, index) => {
    const now = words.remarks[index] ?? text;
    return now.trim() === text ? [] : [{ number: index + 1, text: now }];
  });

const isAsBefore = (content: TextContent, words: Words) =>
  words.text.trim() === content.text && reworded(content, words).length === 0;

/** Whether a version is what came of these words: its answer may have got lost. */
const cameOf = ({ author, content }: TextVersion, words: Words) =>
  author.kind === "human" &&
  content.text === words.text.trim() &&
  content.remarks.map(({ text }) => text).join("\n\n") ===
    words.remarks
      .map((text) => text.trim())
      .filter(Boolean)
      .join("\n\n");

/** Editing the newest version. What is half written is a draft, which outlives the page. */
export function useEditing({ text, versions }: OutboxDetail, newest: TextVersion): Editing {
  const { worksite, number } = text;
  const [draft, keep] = useDraft(`outbox:${worksite}:${number}:edit`);
  const stored = useMemo(() => readWords(draft.text), [draft.text]);
  const on = versions.find((one) => one.number === stored?.on);
  const isSaved = stored !== null && newest.number > stored.on && cameOf(newest, stored);
  const words = on && !isSaved ? stored : null;
  const put = (next: Words | null) => keep({ text: next ? JSON.stringify(next) : "" });
  // biome-ignore lint/correctness/useExhaustiveDependencies: `put` is new on each draw
  useEffect(() => {
    if (isSaved) put(null);
  }, [isSaved]);

  const isShown = words !== null && !words.isAside && isOpen(text.standing.stage);
  return {
    words: isShown ? words : null,
    version: (isShown && on) || newest,
    isLate: isShown && words.on !== newest.number,
    hasAside: words?.isAside === true,
    begin: () => {
      if (!words || !on) return put(wordsOf(newest));
      // What the person worded goes on, on the version that they have read by now. The rest is as that one has it.
      const { content } = on;
      const same = goingOnFrom(newest.content.remarks, content.remarks);
      const own = new Map(
        reworded(content, words).map(({ number, text }) => [content.remarks[number - 1], text]),
      );
      const homeless = [...own].flatMap(([remark, text]) =>
        !remark || same.includes(remark) || !text.trim()
          ? []
          : [{ where: `${remark.path}, line ${remark.first}`, text }],
      );
      put({
        on: newest.number,
        text: words.text.trim() === content.text ? newest.content.text : words.text,
        remarks: newest.content.remarks.map(({ text }, index) => own.get(same[index]) ?? text),
        homeless: [...(words.homeless ?? []), ...homeless],
      });
    },
    write: (next) => words && put({ ...words, ...next }),
    putAside: () => words && put({ ...words, isAside: true }),
    drop: () => put(null),
    save: async () => {
      if (!words || !on) return;
      if (!isAsBefore(on.content, words)) {
        await actOnText(worksite, number, {
          action: "edit",
          on: words.on,
          text: words.text,
          remarks: reworded(on.content, words),
        });
      }
      put(null);
    },
  };
}
