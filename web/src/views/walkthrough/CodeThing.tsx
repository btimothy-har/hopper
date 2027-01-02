import { useMemo } from "preact/hooks";
import { queries, useQueries, useQuery } from "../../data";
import { Loaded } from "../../ui/Loaded";
import { codePlaces, linesIn } from "../../walkthrough/code";
import type { FileChange } from "../../wire";
import { CodeFile } from "./CodeFile";
import { type Of, Shown } from "./Shown";
import { useFrom } from "./source";

interface Props {
  id: string;
  thing: Of<"code">;
}

/** Code that an agent named. It says only which, and the lines are as git had them. */
export const CodeThing = (props: Props) =>
  props.thing.versions.length > 1 ? <Versions {...props} /> : <OneFile {...props} />;

/** A file has a frame of its own, which folds, so that one alone needs none around it. */
function OneFile({ id, thing: { name, versions } }: Props) {
  const { worksite, number } = useFrom();
  const [version] = versions;
  const answer = useQuery(queries.walkthroughDiff(worksite, number, version?.file ?? ""));
  return (
    <Loaded answer={answer}>
      {({ files: [found] }) =>
        found && (
          <CodeFile
            id={id}
            file={found}
            name={[name, version?.name].filter(Boolean).join(", ")}
            asked={version?.lines}
            points={version?.points}
          />
        )
      }
    </Loaded>
  );
}

function Versions({ id, thing }: Props) {
  const { worksite, number } = useFrom();
  const answers = useQueries(
    thing.versions.map(({ file }) => queries.walkthroughDiff(worksite, number, file)),
  );
  const files = answers.map(({ data, error }) => data?.files[0] ?? (error ? null : undefined));
  // biome-ignore lint/correctness/useExhaustiveDependencies: the files themselves are what it hangs on
  const places = useMemo(
    () =>
      files.includes(undefined)
        ? null
        : files.map((file) => (file ? codePlaces(linesIn(file)) : [])),
    [...files],
  );
  if (!places) return <p class="loading">Loading…</p>;
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at }) => (
        // Each one anew, so that it is open also where the one before it was folded.
        <Version
          key={at}
          id={`${id}/${at}`}
          at={at}
          file={files[at]}
          version={thing.versions[at]}
        />
      )}
    </Shown>
  );
}

function Version({
  id,
  at,
  file,
  version,
}: {
  id: string;
  at: number;
  file: FileChange | null | undefined;
  version: Of<"code">["versions"][number] | undefined;
}) {
  if (!version) return null;
  if (!file) return <p class="code-cut">{version.file} could not be read.</p>;
  return (
    <CodeFile id={id} file={file} asked={version.lines} points={version.points} version={at + 1} />
  );
}
