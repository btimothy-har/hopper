import { useEffect, useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import type { AgentId } from "../wire";
import { type CheckRun, checkRuns, spentWords } from "../words";

/** The time, read again every few seconds while something is counted from it. */
function useNow(counting: boolean): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!counting) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 5000);
    return () => clearInterval(timer);
  }, [counting]);
  return now;
}

/**
 * How long the checks of a Job's newest blueprint take, and the way to what was done in each. What the blueprint says is
 * between the Operator and its Foreman.
 */
export function Checks({
  id,
  onOpen,
}: {
  id: AgentId;
  /** The person wants to see what was done in a run. */
  onOpen: (blueprint: number, run: CheckRun) => void;
}) {
  // Those that are not over come first, and the newest first among them.
  const blueprint = useQuery(queries.blueprints(id)).data?.blueprints[0];
  const checking = blueprint?.stage === "checking";
  const now = useNow(checking);
  if (!blueprint) return null;

  const runs = checkRuns(blueprint, now);
  const running = runs.find((run) => run.spent.how === "running");
  const before = runs.filter((run) => run !== running);
  return (
    <>
      {running && (
        <p class="session-line">
          Step {running.step} is being checked: look {running.look}, {spentWords(running.spent)}.
        </p>
      )}
      {before.length > 0 && (
        <details class="ticket-more check-times">
          <summary>How long the checks took</summary>
          <ul>
            {before.map((run, at) => (
              // Runs are only ever added at the end.
              <li key={at}>
                Step {run.step}, look {run.look}: {spentWords(run.spent)}{" "}
                <button
                  type="button"
                  class="link"
                  aria-label={`What it did in step ${run.step}, look ${run.look}, run ${run.run}`}
                  onClick={() => onOpen(blueprint.id, run)}
                >
                  What it did
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
