import { queries, useQuery } from "../../data";
import { Loaded } from "../../ui/Loaded";
import type { Version } from "../../wire";
import { CodeFile } from "./CodeFile";
import { useFrom } from "./source";

/** Code that an agent named. It says only which, and the lines are as git had them. */
export function CodeThing({
  id,
  name,
  version: { name: versionName, file, lines, points },
}: {
  id: string;
  name: string;
  version: Version<{ file: string; lines: string | null }>;
}) {
  const { worksite, number } = useFrom();
  const answer = useQuery(queries.walkthroughDiff(worksite, number, file));
  return (
    <Loaded answer={answer}>
      {({ files: [found] }) =>
        found && (
          <CodeFile
            file={found}
            name={[name, versionName].filter(Boolean).join(", ")}
            asked={lines}
            points={points}
            id={id}
          />
        )
      }
    </Loaded>
  );
}
