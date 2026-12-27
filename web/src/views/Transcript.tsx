import { useCallback, useMemo, useState } from "preact/hooks";
import { api } from "../data";
import { Markdown } from "../markdown";
import { POLL, usePolling } from "../polling";
import { type Item, itemsOf, withMore } from "../transcript";
import { Time } from "../ui/bits";
import { Failure } from "../ui/Dialog";
import type { Agent, AgentId, TranscriptEntry, TranscriptResponse, WorksiteKey } from "../wire";
import { type CheckRun, clock, lengthWords, personName } from "../words";
import { FromTheEnd } from "./Conversation";

const SHOWN = 200;

type ReadPage = (from: string | null) => Promise<TranscriptResponse>;

/** What was said and done in the session of an agent, as it goes on. */
export function Transcript({ id, agent }: { id: AgentId; agent: Agent }) {
  const page = useCallback<ReadPage>((from) => api.transcript(id, from), [id]);
  return <Entries page={page} speaker={personName(agent.person)} worksite={agent.worksite} />;
}

/** What a Checker did in one run of a check. */
export function CheckRecord({
  blueprint,
  run,
  worksite,
  onClose,
}: {
  blueprint: number;
  run: CheckRun;
  worksite: WorksiteKey;
  onClose: () => void;
}) {
  const page = useCallback<ReadPage>(
    (from) => api.checkRecord(blueprint, run.step, run.run, from),
    [blueprint, run.step, run.run],
  );
  return (
    <section class="session-body" aria-label="What the Checker did">
      <div class="check-record">
        <h2>
          What the Checker did: step {run.step}, look {run.look}
        </h2>
        <p class="quiet">
          Keys are hidden by their form or by the name beside them. One of an unknown form can get
          through, so look before you pass this on.
        </p>
        <button type="button" class="button" onClick={onClose}>
          Back to the session
        </button>
      </div>
      <Entries page={page} speaker="Checker" worksite={worksite} />
    </section>
  );
}

function Entries({
  page,
  speaker,
  worksite,
}: {
  page: ReadPage;
  /** Who says what is said. */
  speaker: string;
  worksite: WorksiteKey;
}) {
  const [entries, setEntries] = useState<readonly TranscriptEntry[] | null>(null);
  const [shown, setShown] = useState(SHOWN);
  const read = useMemo(() => {
    let next: string | null = null;
    let caughtUp = false;
    return async (stopped: () => boolean) => {
      const answer = await page(next);
      if (stopped()) return POLL;
      next = answer.next;
      setEntries((held) => withMore(held ?? [], answer));
      // Page after page up to the end, and calmly from then on, however much the agent writes.
      if (answer.fresh) caughtUp = false;
      if (answer.entries.length === 0) caughtUp = true;
      return caughtUp ? POLL : 0;
    };
  }, [page]);
  const failure = usePolling(read);
  const items = useMemo(() => itemsOf(entries ?? []), [entries]);
  const from = Math.max(0, items.length - shown);

  return (
    <div class="session-body">
      <Failure message={failure} />
      {entries === null && !failure && <p class="loading">Loading…</p>}
      <FromTheEnd>
        {from > 0 && (
          <div class="older">
            <button type="button" class="button" onClick={() => setShown(shown + SHOWN)}>
              Show earlier entries
            </button>
          </div>
        )}
        {entries !== null && items.length === 0 && (
          <p class="quiet session-empty">Nothing has happened in this session yet.</p>
        )}
        <ol class="transcript" aria-label="Session">
          {items.slice(from).map((item, index) => (
            // Entries are only ever added at the end, so a place in the list is a name.
            <li key={from + index} class={`entry entry-${item.kind}`}>
              <Entry item={item} speaker={speaker} worksite={worksite} />
            </li>
          ))}
        </ol>
      </FromTheEnd>
    </div>
  );
}

const At = ({ at }: { at: number | null }) =>
  at === null ? null : <Time at={at}>{clock(at)}</Time>;

/** How long a call ran, where both ends are known. */
function lengthOf({ at, result }: Extract<Item, { kind: "called" }>): string {
  if (at === null || !result || result.at === null) return "";
  return `, ${lengthWords(result.at - at)}`;
}

function Entry({
  item,
  speaker,
  worksite,
}: {
  item: Item;
  speaker: string;
  worksite: WorksiteKey;
}) {
  switch (item.kind) {
    case "told":
    case "said":
      return (
        <>
          <p class="post-head">
            <strong>{item.kind === "told" ? "Told" : speaker}</strong> <At at={item.at} />
          </p>
          <Markdown text={item.text} worksite={worksite} />
        </>
      );
    case "thought":
      return (
        <details>
          <summary>
            Thought <At at={item.at} />
          </summary>
          <Markdown text={item.text} worksite={worksite} />
        </details>
      );
    case "shortened":
      return (
        <details>
          <summary>
            The conversation was shortened <At at={item.at} />
          </summary>
          <Markdown text={item.summary} worksite={worksite} />
        </details>
      );
    case "called":
      return (
        <details>
          <summary>
            <code>{item.tool}</code>{" "}
            <span class={item.result?.failed ? "failure" : "quiet"}>
              {item.result ? (item.result.failed ? "failed" : "done") : "no answer yet"}
              {lengthOf(item)}
            </span>{" "}
            <At at={item.at} />
          </summary>
          <pre>{JSON.stringify(item.arguments, null, 2)}</pre>
          {item.result && <pre>{item.result.text}</pre>}
        </details>
      );
    case "returned":
      return (
        <details>
          <summary>
            An answer to an earlier call <At at={item.at} />
          </summary>
          <pre>{item.text}</pre>
        </details>
      );
    case "failed":
      return (
        <p class="failure">
          {item.text} <At at={item.at} />
        </p>
      );
  }
}
