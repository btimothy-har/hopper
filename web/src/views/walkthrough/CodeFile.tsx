import { useEffect, useMemo, useState } from "preact/hooks";
import { FoldIcon } from "../../ui/icons";
import { type CodeLine, keyed, shownCode } from "../../walkthrough/code";
import { coloured } from "./colours";
import { LineRow } from "./LineRow";
import { useLettering, usePointed } from "./letters";

/** A file of the repository, whole, with what the work did to it. */
export interface RepositoryFile {
  path: string;
  state: "new" | "changed" | "removed" | "unchanged";
  added: number;
  removed: number;
  lines: CodeLine[];
}

const STATES = { new: "New", changed: null, removed: "Removed", unchanged: "Unchanged" };
const LOOKS = { "+": "added", "-": "removed", " ": undefined };
const NO_POINTS = {};

const Size = ({ added, removed }: { added: number; removed: number }) => (
  <span class="file-size">
    <span class="plus">+{added}</span> <span class="minus">−{removed}</span>
  </span>
);

/** The lines of a file that are to be seen, as git has them: an agent only says which. */
export function CodeFile({
  file,
  name,
  asked,
  points = NO_POINTS,
  thing,
  folded = false,
}: {
  file: RepositoryFile;
  /** What the agent calls it. */
  name?: string;
  /** The lines to show. Without them it is what changed. */
  asked?: string | undefined;
  points?: Record<string, string>;
  /** Its number in the stop. */
  thing: number;
  folded?: boolean;
}) {
  const { tell } = useLettering();
  const [open, setOpen] = useState(!folded);
  const { parts, letters } = useMemo(
    () => shownCode(keyed(file.lines), asked, points),
    [file, asked, points],
  );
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
    tell(
      thing,
      new Map(found.map(([letter, { places }]) => [letter, places[0]?.text.trim() ?? ""])),
    );
  }, [thing, letters, tell]);
  const root = usePointed(
    thing,
    (letter) => letter in points,
    () => setOpen(true),
  );
  const last = file.path.slice(file.path.lastIndexOf("/") + 1);
  const isNamed = name && name !== last && name !== file.path;
  return (
    <section class={open ? "code-file open" : "code-file"} aria-label={file.path} ref={root}>
      <header>
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
          <FoldIcon />
          <span class="file-path">
            {isNamed && <strong class="file-name">{name}</strong>}
            <span class="quiet">{file.path.slice(0, -last.length)}</span>
            <strong>{last}</strong>
          </span>
          {STATES[file.state] && <span class="quiet">{STATES[file.state]}</span>}
          {file.state !== "unchanged" && <Size added={file.added} removed={file.removed} />}
        </button>
      </header>
      {open &&
        parts.map((lines, index) => (
          <div key={`${index} ${lines[0]?.key}`} class="lines">
            {lines.map(({ key, number, sign, text }) => (
              <LineRow
                key={key}
                place={key}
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
    </section>
  );
}
