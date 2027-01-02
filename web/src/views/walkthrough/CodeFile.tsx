import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useMemo, useState } from "preact/hooks";
import { FoldIcon } from "../../ui/icons";
import { type CodeLine, linesIn, shownCode } from "../../walkthrough/code";
import { fileSubject, type Subject } from "../../walkthrough/comments";
import type { Marks } from "../../walkthrough/places";
import type { ChangeKind, Cut, FileChange } from "../../wire";
import { CommentButton } from "./Comments";
import { coloured } from "./colours";
import { isWanted, useCommenting } from "./commenting";
import { LineRow } from "./LineRow";
import { useLettering, usePointed } from "./letters";
import { Places } from "./Places";
import { useWhere } from "./source";

const KINDS: Record<ChangeKind, string | null> = {
  new: "New",
  changed: null,
  removed: "Removed",
  unchanged: "Unchanged",
};
const CUTS: Record<Cut, string> = {
  parts: "Only what changed is here: the file is too large.",
  binary: "Not a text.",
  too_large: "Too large to show.",
};
const LOOKS = { "+": "added", "-": "removed", " ": undefined };
const NO_POINTS = {};

const Size = ({ added, removed }: { added: number; removed: number }) => (
  <span class="file-size">
    <span class="plus">+{added}</span> <span class="minus">−{removed}</span>
  </span>
);

/** What is said of a file before its lines, which the person can fold. */
export function CodeFrame({
  file,
  name,
  subject,
  open,
  onToggle,
  root,
  children,
}: {
  file: Omit<FileChange, "parts">;
  /** What the agent calls it. */
  name?: string | undefined;
  subject: Subject;
  open: boolean;
  onToggle: () => void;
  root?: RefObject<HTMLElement | null>;
  children?: ComponentChildren;
}) {
  const last = file.path.slice(file.path.lastIndexOf("/") + 1);
  const isNamed = name && name !== last && name !== file.path;
  return (
    <section class={open ? "code-file open" : "code-file"} aria-label={file.path} ref={root}>
      <header>
        <button type="button" aria-expanded={open} onClick={onToggle}>
          <FoldIcon />
          <span class="file-path">
            {isNamed && <strong class="file-name">{name}</strong>}
            <span class="quiet">{file.path.slice(0, -last.length)}</span>
            <strong>{last}</strong>
            {file.was && <span class="quiet"> was {file.was}</span>}
          </span>
          {KINDS[file.kind] && <span class="quiet">{KINDS[file.kind]}</span>}
          {file.kind !== "unchanged" && <Size added={file.added} removed={file.removed} />}
        </button>
        {open && <CommentButton subject={subject} />}
      </header>
      {open && file.cut && <p class="code-cut">{CUTS[file.cut]}</p>}
      {open && children}
    </section>
  );
}

const NO_MARKS: Marks = new Map();
const NONE: ReadonlySet<string> = new Set();

/** Parts of a file, with a line between two that are apart. */
export const CodeLines = ({
  parts,
  marks = NO_MARKS,
  lettered = NONE,
}: {
  parts: CodeLine[][];
  marks?: Marks;
  /** The lines that a letter is about, of which only the first has it. */
  lettered?: ReadonlySet<string>;
}) => (
  <>
    {parts.map((lines, index) => (
      <div key={`${index} ${lines[0]?.key}`} class="lines">
        {lines.map(({ key, number, sign, text }, line) => (
          <LineRow
            key={key}
            place={key}
            isFirst={index === 0 && line === 0}
            number={number}
            sign={sign}
            text={text}
            look={[LOOKS[sign], lettered.has(key) && "lettered"].filter(Boolean).join(" ")}
            letters={marks.get(key)}
          >
            {coloured(text)}
          </LineRow>
        ))}
      </div>
    ))}
  </>
);

export const keysOf = (parts: CodeLine[][]) => parts.flat().map(({ key }) => key);

/** Whether a file is unfolded, which it is as soon as the person goes to a comment in it. */
export function useOpen(startsOpen: boolean, subject: Subject) {
  const commenting = useCommenting();
  const wanted = isWanted(commenting, subject);
  const [open, setOpen] = useState(startsOpen || wanted);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each comment that is sought
  useEffect(() => {
    if (wanted) setOpen(true);
  }, [commenting.sought]);
  return [open, setOpen] as const;
}

/** The lines of a file that are to be seen, as git has them: an agent only says which. */
export function CodeFile({
  file,
  name,
  asked,
  points = NO_POINTS,
  id,
  version = 1,
}: {
  file: FileChange;
  /** What the agent calls it. */
  name?: string;
  /** The lines to show. Without them it is what changed. */
  asked?: string | null;
  points?: Record<string, string>;
  /** Tells it from the others on the page. */
  id: string;
  /** Which version of the thing it is, from 1. */
  version?: number;
}) {
  const { tell } = useLettering();
  const where = useWhere();
  const lines = useMemo(() => linesIn(file), [file]);
  const subject = useMemo(
    () => fileSubject({ ...where, version }, file.path, lines),
    [where, version, file, lines],
  );
  const [open, setOpen] = useOpen(true, subject);
  const { parts, letters } = useMemo(() => shownCode(lines, asked, points), [lines, asked, points]);
  const shown = useMemo(() => keysOf(parts), [parts]);
  const marks = useMemo(() => {
    const at = new Map<string, string[]>();
    for (const [letter, { places }] of letters) {
      // On several lines it is written once, at the first.
      const key = places[0]?.key;
      if (key) at.set(key, [...(at.get(key) ?? []), letter]);
    }
    return at;
  }, [letters]);
  const lettered = useMemo(
    () => new Set([...letters.values()].flatMap(({ places }) => places.map(({ key }) => key))),
    [letters],
  );
  useEffect(() => {
    const found = [...letters].filter(([, { places }]) => places.length > 0);
    tell(id, new Map(found.map(([letter, { places }]) => [letter, places[0]?.text.trim() ?? ""])));
  }, [id, letters, tell]);
  const root = usePointed(
    (letter) => letter in points,
    () => setOpen(true),
  );
  return (
    <CodeFrame
      file={file}
      name={name}
      subject={subject}
      open={open}
      onToggle={() => setOpen(!open)}
      root={root}
    >
      <Places subject={subject} shown={shown}>
        <CodeLines parts={parts} marks={marks} lettered={lettered} />
      </Places>
    </CodeFrame>
  );
}
