import { useMemo } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { Loaded } from "../../ui/Loaded";
import { linesIn, shownCode } from "../../walkthrough/code";
import { fileSubject, placesOf } from "../../walkthrough/comments";
import type { ChangedFile, FileChange } from "../../wire";
import { CodeFrame, CodeLines, keysOf, useOpen } from "./CodeFile";
import { useCommenting } from "./commenting";
import { Places } from "./Places";
import { useFrom } from "./source";

/** More than this that are not in any stop are folded as well, since each one that is open is read from the server. */
const OPEN_AT_ONCE = 5;

/** Every file that changed. First those that no stop shows, so that nothing is hidden from the person. */
export function DiffFiles({
  files,
  hrefOf,
}: {
  files: ChangedFile[];
  hrefOf: (stop: number) => string;
}) {
  const rest = files.filter(({ stop }) => stop === null);
  const shown = files.filter(({ stop }) => stop !== null);
  return (
    <>
      {rest.length > 0 && (
        <section class="diff-group" aria-labelledby="not-in-any">
          <h2 id="not-in-any">Not in any stop</h2>
          {rest.map((file) => (
            <DiffFile key={file.path} file={file} startsOpen={rest.length <= OPEN_AT_ONCE} />
          ))}
        </section>
      )}
      {shown.length > 0 && (
        <section class="diff-group" aria-labelledby="in-a-stop">
          <h2 id="in-a-stop">In a stop</h2>
          {shown.map((file) => (
            <div key={file.path} class="diff-shown">
              <DiffFile file={file} />
              {file.stop !== null && <a href={hrefOf(file.stop)}>Stop {file.stop}</a>}
            </div>
          ))}
        </section>
      )}
    </>
  );
}

function DiffFile({ file, startsOpen = false }: { file: ChangedFile; startsOpen?: boolean }) {
  const { comments } = useCommenting();
  const subject = useMemo(() => fileSubject(null, file.path, []), [file.path]);
  const isCommented = comments.some(({ place }) => subject.has(place));
  const [open, setOpen] = useOpen(startsOpen || isCommented, subject);
  return (
    <CodeFrame file={file} subject={subject} open={open} onToggle={() => setOpen(!open)}>
      <Lines path={file.path} />
    </CodeFrame>
  );
}

/** Read once the file is open. */
function Lines({ path }: { path: string }) {
  const { worksite, number } = useFrom();
  const answer = useQuery(queries.walkthroughDiff(worksite, number, path));
  return <Loaded answer={answer}>{({ files: [file] }) => file && <Changes file={file} />}</Loaded>;
}

/** What changed, and every other line that somebody commented on. */
function Changes({ file }: { file: FileChange }) {
  const { comments } = useCommenting();
  const lines = useMemo(() => linesIn(file), [file]);
  const subject = useMemo(() => fileSubject(null, file.path, lines), [file, lines]);
  const parts = useMemo(() => {
    const also = comments.map(({ place }) => placesOf(subject, place).map(({ key }) => key));
    return shownCode(
      lines,
      null,
      {},
      also.filter((keys) => keys.length > 0),
    ).parts;
  }, [lines, subject, comments]);
  const shown = useMemo(() => keysOf(parts), [parts]);
  return (
    <Places subject={subject} shown={shown}>
      {lines.length > 0 && <CodeLines parts={parts} />}
    </Places>
  );
}
