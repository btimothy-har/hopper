import { useState } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { Loaded } from "../../ui/Loaded";
import { linesIn, shownCode } from "../../walkthrough/code";
import type { ChangedFile } from "../../wire";
import { CodeFrame, CodeLines } from "./CodeFile";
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
          <h3 id="not-in-any">Not in any stop</h3>
          {rest.map((file) => (
            <DiffFile key={file.path} file={file} startsOpen={rest.length <= OPEN_AT_ONCE} />
          ))}
        </section>
      )}
      {shown.length > 0 && (
        <section class="diff-group" aria-labelledby="in-a-stop">
          <h3 id="in-a-stop">In a stop</h3>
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
  const [open, setOpen] = useState(startsOpen);
  return (
    <CodeFrame file={file} open={open} onToggle={() => setOpen(!open)}>
      <Lines path={file.path} />
    </CodeFrame>
  );
}

/** Read once the file is open. */
function Lines({ path }: { path: string }) {
  const { worksite, number } = useFrom();
  const answer = useQuery(queries.walkthroughDiff(worksite, number, path));
  return (
    <Loaded answer={answer}>
      {({ files: [file] }) =>
        file &&
        file.parts.length > 0 && <CodeLines parts={shownCode(linesIn(file), null, {}).parts} />
      }
    </Loaded>
  );
}
